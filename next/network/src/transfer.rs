//! Fast transfers into the Pi's RAM over UDP, one chunk to a datagram, many in flight at
//! once. Writing what arrived to the card is a separate step, afterwards.
//!
//! The host starts a session, naming an area of memory, the size and the CRC-32, then
//! sends chunks by number, without waiting. Every so often it asks how things stand, and
//! the Pi answers with the first chunk it's missing and which of the next `HORIZON` it
//! has, so the host resends only what was lost. Chunks land at their own place, so order
//! doesn't matter. Once all have arrived, the Pi checks the CRC-32 over the whole area.
//!
//! The datagrams, all little-endian:
//! - Start: `1`, session `u32`, area `u8`, size `u32`, CRC-32 `u32`
//! - Chunk: `2`, session `u32`, chunk `u32`, its data: `CHUNK_BYTES`, or what's left
//! - Ask: `3`. Also how a host finds the Pi, broadcast before it knows its address
//! - Status, the Pi's answer to a start or an ask: `4`, session `u32`, state `u8`, first
//!   missing chunk `u32`, then a bit for each of the `HORIZON` chunks after it, set if it
//!   arrived, least significant first

use protocol::crc32;

/// "KK", beside the console's ports.
pub const PORT: u16 = 0x4B4B;
/// The data in one chunk, as much as fits in a datagram after its header, rounded down.
pub const CHUNK_BYTES: usize = 1440;
/// How far past the first missing chunk a status reports, and so how far ahead of it a
/// host can send.
pub const HORIZON: u32 = 256;
const HORIZON_BYTES: usize = HORIZON as usize / 8;
/// The most memory one transfer can fill.
pub const MAX_BYTES: usize = 12 * 1024 * 1024;
const MAX_CHUNKS: usize = MAX_BYTES.div_ceil(CHUNK_BYTES);

const START: u8 = 1;
const CHUNK: u8 = 2;
const ASK: u8 = 3;
const STATUS: u8 = 4;
const START_BYTES: usize = 14;
pub const CHUNK_HEADER_BYTES: usize = 9;
pub const STATUS_BYTES: usize = 10 + HORIZON_BYTES;

// A chunk and its header fit in one datagram.
const _: () = assert!(CHUNK_HEADER_BYTES + CHUNK_BYTES <= crate::frame::MAX_UDP_PAYLOAD_BYTES);

/// Where a transfer goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Area {
    /// The upload memory, which an install then writes to the card.
    Upload = 0,
}

impl Area {
    fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Upload),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    /// Nothing started since boot.
    Idle = 0,
    Receiving = 1,
    /// Every chunk arrived and the CRC-32 matched.
    Complete = 2,
    /// Every chunk arrived, but the CRC-32 didn't match.
    BadChecksum = 3,
    /// The start asked for an area that doesn't exist or is too small.
    Refused = 4,
}

impl State {
    fn from_code(code: u8) -> Option<Self> {
        [Self::Idle, Self::Receiving, Self::Complete, Self::BadChecksum, Self::Refused].into_iter().find(|state| *state as u8 == code)
    }
}

/// A status, as the host reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub session: u32,
    pub state: State,
    pub first_missing: u32,
    pub arrived: [u8; HORIZON_BYTES],
}

impl Status {
    /// Whether `chunk` has arrived, as far as this says: everything before the first missing
    /// one has, and nothing past the horizon is known to.
    pub fn has(&self, chunk: u32) -> bool {
        if chunk < self.first_missing {
            return true;
        }
        let ahead = chunk - self.first_missing;
        ahead < HORIZON && self.arrived[(ahead / 8) as usize] & 1 << (ahead % 8) != 0
    }

    pub fn parse(datagram: &[u8]) -> Option<Self> {
        if datagram.len() != STATUS_BYTES || datagram[0] != STATUS {
            return None;
        }
        Some(Self {
            session: u32_at(datagram, 1),
            state: State::from_code(datagram[5])?,
            first_missing: u32_at(datagram, 6),
            arrived: datagram[10..].try_into().unwrap(),
        })
    }
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

pub fn start(session: u32, area: Area, size: u32, crc32: u32) -> [u8; START_BYTES] {
    let mut datagram = [0; START_BYTES];
    datagram[0] = START;
    datagram[1..5].copy_from_slice(&session.to_le_bytes());
    datagram[5] = area as u8;
    datagram[6..10].copy_from_slice(&size.to_le_bytes());
    datagram[10..14].copy_from_slice(&crc32.to_le_bytes());
    datagram
}

pub fn ask() -> [u8; 1] {
    [ASK]
}

/// Writes chunk `chunk` of `contents` into `datagram` and returns its length.
pub fn chunk(session: u32, chunk: u32, contents: &[u8], datagram: &mut [u8]) -> usize {
    let start = chunk as usize * CHUNK_BYTES;
    let data = &contents[start..(start + CHUNK_BYTES).min(contents.len())];
    datagram[0] = CHUNK;
    datagram[1..5].copy_from_slice(&session.to_le_bytes());
    datagram[5..9].copy_from_slice(&chunk.to_le_bytes());
    datagram[CHUNK_HEADER_BYTES..CHUNK_HEADER_BYTES + data.len()].copy_from_slice(data);
    CHUNK_HEADER_BYTES + data.len()
}

pub fn chunk_count(size: u32) -> u32 {
    (size as usize).div_ceil(CHUNK_BYTES) as u32
}

/// The memory transfers can fill, which the kernel provides and the tests fake.
pub trait Memory {
    fn area(&mut self, area: Area) -> &mut [u8];
}

/// The Pi's side.
pub struct Receiver {
    session: u32,
    state: State,
    area: Area,
    size: u32,
    crc32: u32,
    first_missing: u32,
    arrived: [u8; MAX_CHUNKS.div_ceil(8)],
}

impl Default for Receiver {
    fn default() -> Self {
        Self::new()
    }
}

impl Receiver {
    pub const fn new() -> Self {
        Self { session: 0, state: State::Idle, area: Area::Upload, size: 0, crc32: 0, first_missing: 0, arrived: [0; MAX_CHUNKS.div_ceil(8)] }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn session(&self) -> u32 {
        self.session
    }

    /// The size of the current or last transfer.
    pub fn size(&self) -> u32 {
        self.size
    }

    fn has(&self, chunk: u32) -> bool {
        self.arrived[chunk as usize / 8] & 1 << (chunk % 8) != 0
    }

    /// Handles a datagram, and returns the status to send back, if it calls for one.
    pub fn receive(&mut self, datagram: &[u8], memory: &mut impl Memory) -> Option<[u8; STATUS_BYTES]> {
        match *datagram.first()? {
            START if datagram.len() == START_BYTES => {
                let session = u32_at(datagram, 1);
                // A start sent again, as its status was lost, changes nothing.
                if session != self.session || self.state == State::Idle {
                    self.begin(session, datagram, memory);
                }
                Some(self.status())
            }
            CHUNK if datagram.len() > CHUNK_HEADER_BYTES => {
                self.store(u32_at(datagram, 1), u32_at(datagram, 5), &datagram[CHUNK_HEADER_BYTES..], memory);
                None
            }
            ASK if datagram.len() == 1 => Some(self.status()),
            _ => None,
        }
    }

    fn begin(&mut self, session: u32, datagram: &[u8], memory: &mut impl Memory) {
        let (size, crc32) = (u32_at(datagram, 6), u32_at(datagram, 10));
        self.session = session;
        self.first_missing = 0;
        self.arrived.fill(0);
        let mut fits = |area| size > 0 && size as usize <= MAX_BYTES && size as usize <= memory.area(area).len();
        match Area::from_code(datagram[5]).filter(|area| fits(*area)) {
            Some(area) => {
                (self.area, self.size, self.crc32, self.state) = (area, size, crc32, State::Receiving);
            }
            None => self.state = State::Refused,
        }
    }

    fn store(&mut self, session: u32, chunk: u32, data: &[u8], memory: &mut impl Memory) {
        let chunks = chunk_count(self.size);
        // A chunk arriving twice is copied twice, the same both times.
        if session != self.session || self.state != State::Receiving || chunk >= chunks {
            return;
        }
        let start = chunk as usize * CHUNK_BYTES;
        let expected = (self.size as usize - start).min(CHUNK_BYTES);
        if data.len() != expected {
            return;
        }
        let area = memory.area(self.area);
        area[start..start + expected].copy_from_slice(data);
        self.arrived[chunk as usize / 8] |= 1 << (chunk % 8);
        while self.first_missing < chunks && self.has(self.first_missing) {
            self.first_missing += 1;
        }
        if self.first_missing == chunks {
            let whole = &memory.area(self.area)[..self.size as usize];
            self.state = if crc32(whole) == self.crc32 { State::Complete } else { State::BadChecksum };
        }
    }

    fn status(&self) -> [u8; STATUS_BYTES] {
        let mut datagram = [0; STATUS_BYTES];
        datagram[0] = STATUS;
        datagram[1..5].copy_from_slice(&self.session.to_le_bytes());
        datagram[5] = self.state as u8;
        datagram[6..10].copy_from_slice(&self.first_missing.to_le_bytes());
        for ahead in 0..HORIZON {
            let chunk = self.first_missing + ahead;
            if (chunk as usize) < MAX_CHUNKS && self.has(chunk) {
                datagram[10 + (ahead / 8) as usize] |= 1 << (ahead % 8);
            }
        }
        datagram
    }
}

/// The host's side: which chunks to send next, given the latest status.
pub struct Sender {
    chunks: u32,
    /// Every chunk before this has been sent at least once.
    sent_up_to: u32,
}

impl Sender {
    pub fn new(size: u32) -> Self {
        Self { chunks: chunk_count(size), sent_up_to: 0 }
    }

    /// Fills `next` with the chunks to send now, up to its length, and returns how many.
    /// First those the status shows were lost, then new ones, as far as the horizon lets
    /// the Pi report on them. Ask for a status after sending them: by then everything
    /// sent has either arrived or been lost.
    pub fn next(&mut self, status: &Status, next: &mut [u32]) -> usize {
        let horizon = status.first_missing.saturating_add(HORIZON).min(self.chunks);
        let mut count = 0;
        let lost = (status.first_missing..self.sent_up_to.min(horizon)).filter(|chunk| !status.has(*chunk));
        let new = self.sent_up_to.max(status.first_missing)..horizon;
        for chunk in lost.chain(new).take(next.len()) {
            next[count] = chunk;
            count += 1;
            self.sent_up_to = self.sent_up_to.max(chunk + 1);
        }
        count
    }
}

#[cfg(test)]
mod tests;
