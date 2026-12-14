//! Network frames over the chip: Ethernet frames, on SDPCM's data channel, each behind a
//! BDC header, as Plan 9's `transmit` and `rproc` carry them. The firmware says in every
//! frame's header how far the host may send, its window, and whether it's to stop sending
//! data for now, its flow control.

use crate::control::{Frame, FRAME_HEADER_BYTES, MOST_FRAME_BYTES};

/// The BDC header: its flags, the priority, more flags, then how many words more of it
/// there are, which the firmware may use and the host doesn't.
pub const BDC_HEADER_BYTES: usize = 4;
const BDC_VERSION_2: u8 = 0x20;
const BDC_EXTRA_WORDS: usize = 3;
const WORD_BYTES: usize = 4;
/// The SDPCM channel for data.
const DATA_CHANNEL: u8 = 2;
// The header's fields that `control` doesn't write.
const CHECK: usize = 2;
const SEQUENCE: usize = 4;
const CHANNEL: usize = 5;
const DATA_OFFSET: usize = 7;
/// In the header's flow control byte: the data channel's to stop.
const DATA_STOPPED: u8 = 1 << 2;
/// Sequence numbers ahead of the window, by wrapping, are behind it.
const HALF_THE_SEQUENCE: u8 = 0x80;

/// The most an Ethernet frame sent can be.
pub const MOST_ETHERNET_BYTES: usize = MOST_FRAME_BYTES - FRAME_HEADER_BYTES - BDC_HEADER_BYTES;

/// Writes into `out` a data frame carrying the Ethernet frame `ethernet`, returning its
/// length padded to a whole word, or `None` if it doesn't fit.
pub fn encode(out: &mut [u8], sequence: u8, ethernet: &[u8]) -> Option<usize> {
    let length = FRAME_HEADER_BYTES + BDC_HEADER_BYTES + ethernet.len();
    let padded = length.next_multiple_of(WORD_BYTES);
    let frame = out.get_mut(..padded).filter(|_| padded <= MOST_FRAME_BYTES)?;
    frame.fill(0);
    let length16 = length as u16;
    frame[..CHECK].copy_from_slice(&length16.to_le_bytes());
    frame[CHECK..SEQUENCE].copy_from_slice(&(!length16).to_le_bytes());
    frame[SEQUENCE] = sequence;
    frame[CHANNEL] = DATA_CHANNEL;
    frame[DATA_OFFSET] = FRAME_HEADER_BYTES as u8;
    frame[FRAME_HEADER_BYTES] = BDC_VERSION_2;
    frame[FRAME_HEADER_BYTES + BDC_HEADER_BYTES..length].copy_from_slice(ethernet);
    Some(padded)
}

/// The Ethernet frame in data frame `frame`, read whole, past its BDC header.
pub fn ethernet<'a>(frame: &'a [u8], header: &Frame) -> Option<&'a [u8]> {
    let end = header.length.min(frame.len());
    let bdc = frame.get(header.data_offset..end)?;
    let skip = BDC_HEADER_BYTES + usize::from(*bdc.get(BDC_EXTRA_WORDS)?) * WORD_BYTES;
    bdc.get(skip..).filter(|ethernet| !ethernet.is_empty())
}

/// Whether the firmware will take a data frame numbered `sequence`, as its last header
/// left the window and flow control.
pub fn may_send(sequence: u8, window: u8, flow: u8) -> bool {
    let room = window.wrapping_sub(sequence);
    room != 0 && room < HALF_THE_SEQUENCE && flow & DATA_STOPPED == 0
}
