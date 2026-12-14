//! Wired Xbox One and Series controllers, which speak GIP, through the `gip` crate: woken
//! with its power-on packet on their interrupt OUT endpoint, then read from their IN one,
//! with the Xbox button's packets acknowledged as they ask.

use super::describe::Place;
use super::endpoints::Endpoint;
use super::hid::Input;
use super::rings::Running;
use crate::input::offers;
use crate::time::uptime_microseconds;
use actions::pad::PadActions;
use gip::{Packet, Pad};

/// Commands are a byte, and each is reported once the first time it's seen.
const COMMANDS: usize = 256;
const BITS_PER_WORD: usize = 64;

/// What's kept for one controller.
pub struct Controller {
    pad: Pad,
    /// What it last reported, to tell what's newly pressed.
    actions: PadActions,
    /// The next packet's sequence number, which the controller expects to count up.
    sequence: u8,
    awake: bool,
    /// The commands reported so far that this doesn't read.
    seen: [u64; COMMANDS / BITS_PER_WORD],
}

impl Controller {
    /// Wakes the controller on `out`. Until it's woken, it sends nothing.
    pub fn start(running: &mut Running, out: &mut Endpoint) -> Self {
        let mut controller = Self { pad: Pad::default(), actions: PadActions::new(), sequence: 0, awake: false, seen: [0; COMMANDS / BITS_PER_WORD] };
        let sequence = controller.next_sequence();
        running.queue_out(out, &gip::power_on(sequence));
        controller
    }

    fn next_sequence(&mut self) -> u8 {
        let sequence = self.sequence;
        self.sequence = self.sequence.wrapping_add(1);
        sequence
    }

    /// Reads one packet from the controller, hands its state and any new actions to `input`,
    /// and answers on `out` if the packet asks.
    pub fn packet(&mut self, running: &mut Running, out: &mut Endpoint, place: Place, bytes: &[u8], input: &mut impl FnMut(Input)) {
        if !self.awake {
            self.awake = true;
            println!("USB: {place}: the controller is awake.");
        }
        let Some(packet) = gip::decode(bytes) else {
            println!("USB: {place}: a controller packet too short to read, {} bytes: {:02x?}.", bytes.len(), bytes);
            return;
        };
        match packet {
            Packet::Guide { sequence, wants_acknowledgement: true, .. } => running.queue_out(out, &gip::guide_acknowledgement(sequence)),
            // It missed the power-on sent when it was started, so it's sent again.
            Packet::Announce => {
                println!("USB: {place}: the controller announced itself, so waking it again.");
                let sequence = self.next_sequence();
                running.queue_out(out, &gip::power_on(sequence));
            }
            Packet::Other { command } => {
                let (word, bit) = (usize::from(command) / BITS_PER_WORD, usize::from(command) % BITS_PER_WORD);
                if self.seen[word] & 1 << bit == 0 {
                    self.seen[word] |= 1 << bit;
                    println!("USB: {place}: the controller sent command {command:#04x}, which isn't read: {:02x?}.", bytes);
                }
            }
            Packet::Guide { .. } | Packet::Input { .. } => {}
        }
        self.pad.apply(&packet);
        self.actions.report(&self.pad, uptime_microseconds(), &offers()).for_each(|action| input(Input::Action(action)));
        input(Input::Pad(self.actions.reported(&self.pad)));
    }
}
