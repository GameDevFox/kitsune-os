//! Requests to the running firmware and their answers, over function 2: a command sent in a
//! frame, then frames read until its answer comes, events kept for later and network frames
//! dropped meanwhile; and network frames sent and received, as far as the firmware's window
//! allows. Between empty
//! reads, the SDIO core's interrupts are acknowledged, its mailbox too, as Plan 9's
//! `intwait` does.

use sdio::extended::transfer;
use sdio::{Bus, Data};

use crate::backplane::{read_u32, write_u32};
use crate::control::{answer, encode, variable, Channel, Frame, FRAME_HEADER_BYTES, GET_VARIABLE, MOST_FRAME_BYTES, MOST_NAME_BYTES, SET_VARIABLE};
use crate::data::{self, may_send};
use crate::events::Event;
use crate::Error;

const PACKETS: u32 = 2;
const PACKET_BLOCK_BYTES: usize = 512;
/// Function 2's frames come and go at one address, as through a FIFO.
const FIFO: u32 = 0;
const WORD_BYTES: usize = 4;
// The SDIO core's interrupts, its mailbox from the firmware, and the host's to it.
const SDIO_INTERRUPTS: u32 = 0x20;
const MAILBOX: u32 = 1 << 7;
const TO_FIRMWARE: u32 = 0x40;
const FROM_FIRMWARE: u32 = 0x4c;
const ACKNOWLEDGE: u32 = 2;
/// How long between polls, a millisecond, and how many to wait for an answer: a second.
const POLL_MICROSECONDS: u32 = 1_000;
const MOST_POLLS: usize = 1_000;
/// Events that come while a request waits for its answer are kept for `next_event`, up to
/// this many; any more are dropped.
const MOST_KEPT_EVENTS: usize = 4;

/// The state requests share: the next frame's sequence number, the last request's ID, and
/// events kept, each its payload and how long it is, oldest first.
pub struct Link {
    sdio_core: u32,
    sequence: u8,
    id: u16,
    frame: [u8; MOST_FRAME_BYTES],
    kept: [([u8; MOST_FRAME_BYTES], usize); MOST_KEPT_EVENTS],
    kept_count: usize,
    /// As the last frame read left them: the firmware's window and flow control.
    window: u8,
    flow: u8,
}

impl Link {
    /// Talks to the firmware through the SDIO core at `sdio_core`.
    pub fn new(sdio_core: u32) -> Self {
        Self { sdio_core, sequence: 0, id: 0, frame: [0; MOST_FRAME_BYTES], kept: [([0; MOST_FRAME_BYTES], 0); MOST_KEPT_EVENTS], kept_count: 0, window: 0, flow: 0 }
    }

    /// Sends command `command` with `payload`, setting if `sets`, and copies the answer's
    /// data into `reply`, returning how much there was.
    pub fn request(&mut self, bus: &mut dyn Bus, command: u32, sets: bool, payload: &[u8], reply: &mut [u8]) -> Result<usize, Error> {
        self.id = self.id.wrapping_add(1);
        let length = encode(&mut self.frame, self.sequence, self.id, command, sets, payload, reply.len()).ok_or(Error::TooBig)?;
        transfer(bus, PACKETS, FIFO, Data::Write(&self.frame[..length]), PACKET_BLOCK_BYTES, false)?;
        self.sequence = self.sequence.wrapping_add(1);
        for _ in 0..MOST_POLLS {
            let Some(header) = self.read_frame(bus)? else {
                self.acknowledge(bus)?;
                bus.wait_microseconds(POLL_MICROSECONDS);
                continue;
            };
            if header.channel == Channel::Event {
                self.keep(&header);
            }
            if header.channel != Channel::Control {
                continue;
            }
            let Some(found) = answer(&self.frame, &header).filter(|found| found.id == self.id) else { continue };
            if found.status != 0 {
                return Err(Error::Refused(found.status));
            }
            let size = found.data.len().min(reply.len());
            reply[..size].copy_from_slice(&found.data[..size]);
            return Ok(size);
        }
        Err(Error::NoAnswer)
    }

    /// Keeps the event frame just read, if there's room.
    fn keep(&mut self, header: &Frame) {
        if self.kept_count == MOST_KEPT_EVENTS {
            return;
        }
        let end = header.length.min(MOST_FRAME_BYTES);
        let payload = &self.frame[header.data_offset.min(end)..end];
        let (bytes, length) = &mut self.kept[self.kept_count];
        bytes[..payload.len()].copy_from_slice(payload);
        *length = payload.len();
        self.kept_count += 1;
    }

    /// Waits up to `milliseconds` for the next event, those kept first, skipping other frames.
    pub fn next_event(&mut self, bus: &mut dyn Bus, milliseconds: usize) -> Result<Option<Event<'_>>, Error> {
        while self.kept_count > 0 {
            let (bytes, length) = self.kept[0];
            self.kept.rotate_left(1);
            self.kept_count -= 1;
            self.frame[..length].copy_from_slice(&bytes[..length]);
            if Event::parse(&self.frame[..length]).is_some() {
                return Ok(Event::parse(&self.frame[..length]));
            }
        }
        let mut waited = 0;
        while waited < milliseconds {
            let Some(header) = self.read_frame(bus)? else {
                self.acknowledge(bus)?;
                bus.wait_microseconds(POLL_MICROSECONDS);
                waited += 1;
                continue;
            };
            let end = header.length.min(MOST_FRAME_BYTES);
            let payload = header.data_offset.min(end)..end;
            if header.channel == Channel::Event && Event::parse(&self.frame[payload.clone()]).is_some() {
                return Ok(Event::parse(&self.frame[payload]));
            }
        }
        Ok(None)
    }

    /// Reads the next frame into `frame`, if there is one.
    fn read_frame(&mut self, bus: &mut dyn Bus) -> Result<Option<Frame>, Error> {
        let mut header = [0; FRAME_HEADER_BYTES];
        transfer(bus, PACKETS, FIFO, Data::Read(&mut header), PACKET_BLOCK_BYTES, false)?;
        let frame = match Frame::parse(&header) {
            None => return Ok(None),
            Some(Err(())) => return Err(Error::BadFrame),
            Some(Ok(frame)) => frame,
        };
        (self.window, self.flow) = (frame.window, frame.flow);
        self.frame[..FRAME_HEADER_BYTES].copy_from_slice(&header);
        let rest = (frame.length - FRAME_HEADER_BYTES).next_multiple_of(WORD_BYTES);
        if rest > 0 {
            let end = (FRAME_HEADER_BYTES + rest).min(MOST_FRAME_BYTES);
            transfer(bus, PACKETS, FIFO, Data::Read(&mut self.frame[FRAME_HEADER_BYTES..end]), PACKET_BLOCK_BYTES, false)?;
        }
        Ok(Some(frame))
    }

    /// Sends the Ethernet frame `ethernet`, returning whether it went: not while the
    /// firmware's window is shut, when it's dropped for the protocols above to notice.
    pub fn send(&mut self, bus: &mut dyn Bus, ethernet: &[u8]) -> Result<bool, Error> {
        if !may_send(self.sequence, self.window, self.flow) {
            return Ok(false);
        }
        let length = data::encode(&mut self.frame, self.sequence, ethernet).ok_or(Error::TooBig)?;
        transfer(bus, PACKETS, FIFO, Data::Write(&self.frame[..length]), PACKET_BLOCK_BYTES, false)?;
        self.sequence = self.sequence.wrapping_add(1);
        Ok(true)
    }

    /// Copies the next Ethernet frame received into `out`, returning its length, or `None`
    /// if none's waiting. Events met on the way are kept for `next_event`; anything else is
    /// dropped, and a frame longer than `out` too.
    pub fn receive(&mut self, bus: &mut dyn Bus, out: &mut [u8]) -> Result<Option<usize>, Error> {
        loop {
            let Some(header) = self.read_frame(bus)? else {
                self.acknowledge(bus)?;
                return Ok(None);
            };
            match header.channel {
                Channel::Event => self.keep(&header),
                Channel::Data => {
                    let Some(ethernet) = data::ethernet(&self.frame, &header).filter(|ethernet| ethernet.len() <= out.len()) else { continue };
                    out[..ethernet.len()].copy_from_slice(ethernet);
                    return Ok(Some(ethernet.len()));
                }
                _ => {}
            }
        }
    }

    /// Clears the SDIO core's interrupts, answering its mailbox if the firmware wrote it.
    fn acknowledge(&mut self, bus: &mut dyn Bus) -> Result<(), Error> {
        let interrupts = read_u32(bus, self.sdio_core + SDIO_INTERRUPTS)?;
        if interrupts == 0 {
            return Ok(());
        }
        write_u32(bus, self.sdio_core + SDIO_INTERRUPTS, interrupts)?;
        if interrupts & MAILBOX != 0 {
            read_u32(bus, self.sdio_core + FROM_FIRMWARE)?;
            write_u32(bus, self.sdio_core + TO_FIRMWARE, ACKNOWLEDGE)?;
        }
        Ok(())
    }

    /// Reads variable `name` into `value`, returning how much came.
    pub fn get(&mut self, bus: &mut dyn Bus, name: &str, value: &mut [u8]) -> Result<usize, Error> {
        let mut payload = [0; MOST_NAME_BYTES];
        let length = variable(&mut payload, name, &[]).ok_or(Error::TooBig)?;
        self.request(bus, GET_VARIABLE, false, &payload[..length], value)
    }

    /// Sets variable `name` to `value`.
    pub fn set(&mut self, bus: &mut dyn Bus, name: &str, value: &[u8]) -> Result<(), Error> {
        let mut payload = [0; MOST_FRAME_BYTES];
        let length = variable(&mut payload, name, value).ok_or(Error::TooBig)?;
        self.request(bus, SET_VARIABLE, true, &payload[..length], &mut []).map(|_| ())
    }
}
