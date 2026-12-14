//! The chip once its firmware's running, kept from then on, so the Wi-Fi screen, the checks
//! and the network share it and a network joined stays joined after the screen's left; and
//! the network saved on the card.

use core::cell::UnsafeCell;

use broadcom::control::MOST_FRAME_BYTES;
use broadcom::events::{Event, LINK};
use broadcom::join::{self, Failure as JoinFailure};
use broadcom::link::Link;
use sdio::Bus;
use wifi::saved::{self, Saved, MOST_FILE_BYTES};

use super::firmware::Failure;
use super::scan::{self, Networks};
use crate::board::sdio::Controller;
use crate::{board, taiga};

pub const MOST_NAME_BYTES: usize = 32;
const MAC_BYTES: usize = 6;
/// In a link event's flags: the link's up.
const LINK_UP: u16 = 1;
/// How long a join may take: the supplicant's timeout, 2.5 s, and some.
const JOIN_MICROSECONDS: u32 = 10_000_000;
/// Between reads, while waiting for a join.
const POLL_MICROSECONDS: u32 = 1_000;
const MICROSECONDS_PER_MILLISECOND: u32 = 1_000;

/// Where joining a network has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    /// Since this time, by `board::microseconds`.
    Joining { since: u32 },
    Joined,
    Failed(JoinFailure),
}

pub struct Radio {
    controller: Controller,
    link: Link,
    mac: [u8; MAC_BYTES],
    /// The network joining or joined, by name, and how far that's got.
    name: [u8; MOST_NAME_BYTES],
    name_length: usize,
    state: State,
    /// Network frames sent and received, and the bus failures doing so, for the checks.
    pub sent: u32,
    pub received: u32,
    pub failures: u32,
}

/// Takes in what `event` says about joining: a join's outcome, or the link lost.
fn note(state: &mut State, event: &Event) {
    match *state {
        State::Joining { .. } => match join::outcome(event) {
            Some(Ok(())) => *state = State::Joined,
            Some(Err(failure)) => *state = State::Failed(failure),
            None => {}
        },
        State::Joined if event.kind == LINK && event.flags & LINK_UP == 0 => *state = State::Idle,
        _ => {}
    }
}

struct Shared(UnsafeCell<Option<Radio>>);

// SAFETY: the kernel runs on one core with interrupts masked, so nothing can use it at the
// same time. That must change if either of those does.
unsafe impl Sync for Shared {}

static RADIO: Shared = Shared(UnsafeCell::new(None));

/// The chip, started if it isn't yet, which prints what the checks do and takes about a
/// second; `None` if it won't start.
pub fn radio() -> Option<&'static mut Radio> {
    // Started with nothing borrowed, as starting prints, and printing may reach `running`.
    if running().is_none() {
        keep(super::start()?);
    }
    running()
}

/// The chip, if it's been started, without starting it.
pub fn running() -> Option<&'static mut Radio> {
    // SAFETY: as for `Shared`. Callers don't keep it past the step they need it for, and in
    // particular not while printing, which reaches here from the network.
    unsafe { &mut *RADIO.0.get() }.as_mut()
}

/// Keeps `radio` in place of any before, as the checks start the chip afresh.
/// Forgets the chip, as before starting it afresh.
pub fn forget() {
    // SAFETY: as in `running`.
    unsafe { *RADIO.0.get() = None };
}

pub fn keep(radio: Radio) {
    // SAFETY: as in `running`.
    unsafe { *RADIO.0.get() = Some(radio) };
}

impl Radio {
    pub fn new(controller: Controller, link: Link, mac: [u8; MAC_BYTES]) -> Self {
        Self { controller, link, mac, name: [0; MOST_NAME_BYTES], name_length: 0, state: State::Idle, sent: 0, received: 0, failures: 0 }
    }

    pub fn mac(&self) -> [u8; MAC_BYTES] {
        self.mac
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// The network joining or joined, or last tried.
    pub fn name(&self) -> &[u8] {
        &self.name[..self.name_length]
    }

    pub fn joined(&self) -> Option<&[u8]> {
        (self.state == State::Joined).then(|| self.name())
    }

    fn failed(&mut self) {
        self.failures = self.failures.wrapping_add(1);
    }

    /// Sends the Ethernet frame `frame`, returning whether it went.
    pub fn send(&mut self, frame: &[u8]) -> bool {
        let sent = self.link.send(&mut self.controller, frame).unwrap_or_else(|_| {
            self.failed();
            false
        });
        self.sent = self.sent.wrapping_add(u32::from(sent));
        sent
    }

    /// Copies the next Ethernet frame received into `out`, returning its length, if one's
    /// waiting, and takes in the events met on the way.
    pub fn receive(&mut self, out: &mut [u8]) -> Option<usize> {
        let received = self.link.receive(&mut self.controller, out).unwrap_or_else(|_| {
            self.failed();
            None
        });
        // Kept events cost nothing to read, as no wait means no reads.
        while let Ok(Some(event)) = self.link.next_event(&mut self.controller, 0) {
            note(&mut self.state, &event);
        }
        self.received = self.received.wrapping_add(u32::from(received.is_some()));
        received
    }

    /// Scans every channel, which takes about 3 seconds, taking in the other events met.
    pub fn scan(&mut self) -> Result<Networks, Failure> {
        let state = &mut self.state;
        scan::scan(&mut self.controller, &mut self.link, &mut |event| note(state, event))
    }

    /// Starts joining the WPA2 network `ssid` with `passphrase`, in milliseconds; `poll`
    /// says when it's over.
    pub fn begin_join(&mut self, ssid: &[u8], passphrase: &[u8]) -> Result<(), JoinFailure> {
        self.name_length = ssid.len().min(MOST_NAME_BYTES);
        self.name[..self.name_length].copy_from_slice(&ssid[..self.name_length]);
        self.state = State::Joining { since: board::microseconds() };
        let began = join::begin(&mut self.link, &mut self.controller, ssid, passphrase);
        if let Err(failure) = began {
            self.state = State::Failed(failure);
        }
        began
    }

    /// While joining, reads what's arrived, without waiting, and returns the state once the
    /// join's over, with how long it took, in milliseconds. Network frames meanwhile are
    /// dropped, as there's no address to take them yet.
    pub fn poll(&mut self) -> Option<(State, u32)> {
        let State::Joining { since } = self.state else { return None };
        let mut dropped = [0; MOST_FRAME_BYTES];
        while self.receive(&mut dropped).is_some() {}
        let took = board::microseconds().wrapping_sub(since);
        if self.state == (State::Joining { since }) && took > JOIN_MICROSECONDS {
            self.state = State::Failed(JoinFailure::TimedOut);
        }
        (self.state != State::Joining { since }).then_some((self.state, took / MICROSECONDS_PER_MILLISECOND))
    }

    /// Joins the WPA2 network `ssid` with `passphrase`, waiting seconds until it's over.
    pub fn join(&mut self, ssid: &[u8], passphrase: &[u8]) -> Result<(), JoinFailure> {
        self.begin_join(ssid, passphrase)?;
        loop {
            match self.poll() {
                None => self.controller.wait_microseconds(POLL_MICROSECONDS),
                Some((State::Joined, _)) => return Ok(()),
                Some((State::Failed(failure), _)) => return Err(failure),
                Some(_) => return Err(JoinFailure::TimedOut),
            }
        }
    }
}

/// The network saved on the card: `Ok(None)` if there's none, `Err` if the file isn't one.
pub fn saved() -> Result<Option<Saved>, ()> {
    let mut text = [0; MOST_FILE_BYTES];
    let Some(length) = taiga::read(saved::FILE, &mut text) else { return Ok(None) };
    Saved::read(&text[..length]).map(Some).ok_or(())
}

/// Saves `network` on the card, in place of any before.
pub fn save(network: &Saved) -> Result<(), taiga::SaveError> {
    let mut text = [0; MOST_FILE_BYTES];
    let length = network.write(&mut text);
    taiga::save(saved::FILE, &text[..length])
}
