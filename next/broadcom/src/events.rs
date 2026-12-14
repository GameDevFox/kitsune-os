//! The firmware's events: frames on the event channel, whose payload is a BDC header, then
//! an Ethernet header and Broadcom's own, then the event, big-endian, then its data. As
//! Plan 9's `rproc` and `bcmevent` unwrap them.

/// The BDC header: 4 bytes, the last saying how many more words to skip.
const BDC_BYTES: usize = 4;
const BDC_EXTRA_WORDS: usize = 3;
const WORD_BYTES: usize = 4;
/// The Ethernet header, and Broadcom's after it.
const ETHERNET_HEADER_BYTES: usize = 14;
const BROADCOM_HEADER_BYTES: usize = 10;
/// The event's own header, and its fields.
const EVENT_BYTES: usize = 48;
const FLAGS: usize = 2;
const KIND: usize = 4;
const STATUS: usize = 8;
const REASON: usize = 12;

/// Event types this driver acts on.
pub const SET_SSID: u32 = 0;
pub const LINK: u32 = 16;
pub const SCAN_RESULT: u32 = 69;
/// An escan result's status while more are coming, and once it's done.
pub const PARTIAL: u32 = 8;
pub const SUCCESS: u32 = 0;

/// Events Plan 9 turns off, as too many or of no use: radio, probe requests, interface,
/// probe responses, transmit failures, and 124.
const UNWANTED: [usize; 6] = [40, 44, 54, 71, 20, 124];
pub const MASK_BYTES: usize = 16;

/// The `event_msgs` mask: every event but the unwanted ones.
pub fn mask() -> [u8; MASK_BYTES] {
    let mut mask = [0xff; MASK_BYTES];
    for event in UNWANTED {
        mask[event / u8::BITS as usize] &= !(1 << (event % u8::BITS as usize));
    }
    mask
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event<'a> {
    pub kind: u32,
    pub status: u32,
    pub reason: u32,
    pub flags: u16,
    /// What follows the event's header.
    pub data: &'a [u8],
}

fn be16(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

impl<'a> Event<'a> {
    /// The event in `payload`, an event frame's bytes from its data offset on.
    pub fn parse(payload: &'a [u8]) -> Option<Self> {
        let bdc = BDC_BYTES + usize::from(*payload.get(BDC_EXTRA_WORDS)?) * WORD_BYTES;
        let event = payload.get(bdc + ETHERNET_HEADER_BYTES + BROADCOM_HEADER_BYTES..)?;
        if event.len() < EVENT_BYTES {
            return None;
        }
        Some(Self { kind: be32(event, KIND), status: be32(event, STATUS), reason: be32(event, REASON), flags: be16(event, FLAGS), data: &event[EVENT_BYTES..] })
    }
}
