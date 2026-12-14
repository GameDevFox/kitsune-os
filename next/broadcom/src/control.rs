//! Talking to the running firmware: commands in BCDC headers, carried in SDPCM frames over
//! function 2, as Plan 9's `wlcmd` and `wlreadpkt` send and read them. A frame's header says
//! how long it is, twice, the second time inverted; which channel it's on, control, events
//! or data; and where its payload starts. A command's says which, how long, whether it sets
//! or gets, its request's ID, and, in an answer, its status.

/// The SDPCM header's bytes, and its fields'.
pub const FRAME_HEADER_BYTES: usize = 12;
const CHECK: usize = 2;
const SEQUENCE: usize = 4;
const CHANNEL: usize = 5;
const DATA_OFFSET: usize = 7;
const FLOW: usize = 8;
const WINDOW: usize = 9;
const CHANNEL_MASK: u8 = 0xf;
/// The BCDC header's bytes, and its fields'.
pub const COMMAND_HEADER_BYTES: usize = 16;
const COMMAND_LENGTH: usize = 4;
const FLAGS: usize = 8;
const ID: usize = 10;
const STATUS: usize = 12;
const SETS: u16 = 1 << 1;
/// The longest frame read or written: Plan 9's.
pub const MOST_FRAME_BYTES: usize = 2048;

/// The commands for a named variable, its name then its value.
pub const GET_VARIABLE: u32 = 262;
/// Room for a variable's name, which a get sends alone.
pub const MOST_NAME_BYTES: usize = 64;
pub const SET_VARIABLE: u32 = 263;

/// Which of the firmware's channels a frame is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Control,
    Event,
    Data,
    Other(u8),
}

/// A frame's header, as read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub length: usize,
    pub sequence: u8,
    pub channel: Channel,
    /// Where its payload starts.
    pub data_offset: usize,
    /// The highest sequence number the firmware will take now, for flow control.
    pub window: u8,
    /// Which channels it wants stopped for now, a bit each.
    pub flow: u8,
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

impl Frame {
    /// The header at the start of `bytes`: `None` if there's no frame, its length 0, and
    /// `Some(Err(()))` if its lengths disagree or it's too short or long to be one.
    pub fn parse(bytes: &[u8; FRAME_HEADER_BYTES]) -> Option<Result<Self, ()>> {
        let length = u16_at(bytes, 0);
        if length == 0 {
            return None;
        }
        let usable = length == !u16_at(bytes, CHECK) && (FRAME_HEADER_BYTES..=MOST_FRAME_BYTES).contains(&usize::from(length));
        let channel = match bytes[CHANNEL] & CHANNEL_MASK {
            0 => Channel::Control,
            1 => Channel::Event,
            2 => Channel::Data,
            other => Channel::Other(other),
        };
        Some(usable.then_some(Self { length: length.into(), sequence: bytes[SEQUENCE], channel, data_offset: bytes[DATA_OFFSET].into(), window: bytes[WINDOW], flow: bytes[FLOW] }).ok_or(()))
    }
}

/// Writes into `out` a control frame carrying command `command`: `payload`, then zeros up to
/// `space` bytes, room for the answer. Returns the frame's length, padded to a whole word
/// as the chip moves words, or `None` if `out` is too short.
pub fn encode(out: &mut [u8], sequence: u8, id: u16, command: u32, sets: bool, payload: &[u8], space: usize) -> Option<usize> {
    let space = space.max(payload.len());
    let length = FRAME_HEADER_BYTES + COMMAND_HEADER_BYTES + space;
    let padded = length.next_multiple_of(4);
    let frame = out.get_mut(..padded).filter(|_| padded <= MOST_FRAME_BYTES)?;
    frame.fill(0);
    let length16 = length as u16;
    frame[..CHECK].copy_from_slice(&length16.to_le_bytes());
    frame[CHECK..SEQUENCE].copy_from_slice(&(!length16).to_le_bytes());
    frame[SEQUENCE] = sequence;
    frame[DATA_OFFSET] = FRAME_HEADER_BYTES as u8;
    let header = &mut frame[FRAME_HEADER_BYTES..];
    header[..COMMAND_LENGTH].copy_from_slice(&command.to_le_bytes());
    header[COMMAND_LENGTH..FLAGS].copy_from_slice(&(space as u32).to_le_bytes());
    header[FLAGS..ID].copy_from_slice(&(if sets { SETS } else { 0 }).to_le_bytes());
    header[ID..STATUS].copy_from_slice(&id.to_le_bytes());
    header[COMMAND_HEADER_BYTES..COMMAND_HEADER_BYTES + payload.len()].copy_from_slice(payload);
    Some(padded)
}

/// An answer to a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer<'a> {
    pub id: u16,
    /// 0 if it worked, else the firmware's error, negative.
    pub status: i32,
    pub data: &'a [u8],
}

/// The answer in control frame `frame`, read whole, if it holds one.
pub fn answer<'a>(frame: &'a [u8], header: &Frame) -> Option<Answer<'a>> {
    let end = header.length.min(frame.len());
    let command = frame.get(header.data_offset..end).filter(|command| command.len() >= COMMAND_HEADER_BYTES)?;
    Some(Answer { id: u16_at(command, ID), status: u32_at(command, STATUS) as i32, data: &command[COMMAND_HEADER_BYTES..] })
}

/// A variable's payload in `out`: its name, a NUL, then `value`. Returns its length.
pub fn variable(out: &mut [u8], name: &str, value: &[u8]) -> Option<usize> {
    let length = name.len() + 1 + value.len();
    let payload = out.get_mut(..length)?;
    payload[..name.len()].copy_from_slice(name.as_bytes());
    payload[name.len()] = 0;
    payload[name.len() + 1..].copy_from_slice(value);
    Some(length)
}

// A regulatory piece's header: its flags, its type, its length, and a checksum left 0.
pub const CLM_HEADER_BYTES: usize = 12;
/// How much of the regulatory data goes in each piece: Plan 9's.
pub const CLM_PIECE_BYTES: usize = 1400;
const CLM_TYPE: u16 = 2;
const CLM_FLAG: u16 = 1 << 12;
const FIRST_PIECE: u16 = 1 << 1;
const LAST_PIECE: u16 = 1 << 2;
const CLM_PADDING: usize = 8;

/// The `clmload` value for the piece of the regulatory `blob` at `offset`: a header, then up
/// to `CLM_PIECE_BYTES` of it, the last padded to 8 bytes. Returns its length and whether
/// it's the last.
pub fn clm_piece(out: &mut [u8], blob: &[u8], offset: usize) -> Option<(usize, bool)> {
    let rest = blob.get(offset..)?;
    let last = rest.len() <= CLM_PIECE_BYTES;
    let size = rest.len().min(CLM_PIECE_BYTES);
    // Only the last needs it, as a whole piece is a multiple of 8 already.
    let padded = size.next_multiple_of(CLM_PADDING);
    let piece = out.get_mut(..CLM_HEADER_BYTES + padded)?;
    piece.fill(0);
    let flags = CLM_FLAG | if offset == 0 { FIRST_PIECE } else { 0 } | if last { LAST_PIECE } else { 0 };
    piece[0..2].copy_from_slice(&flags.to_le_bytes());
    piece[2..4].copy_from_slice(&CLM_TYPE.to_le_bytes());
    piece[4..8].copy_from_slice(&(padded as u32).to_le_bytes());
    piece[CLM_HEADER_BYTES..CLM_HEADER_BYTES + size].copy_from_slice(&rest[..size]);
    Some((CLM_HEADER_BYTES + padded, last))
}
