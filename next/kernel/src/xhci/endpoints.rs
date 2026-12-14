//! Interrupt endpoints: IN, such as a keyboard's or a mouse's, and OUT, such as the one a
//! game controller is woken through. They're added to a device with Configure Endpoint,
//! then read or written with a Normal TRB at a time, as Linux's `xhci_endpoint_init` and
//! `xhci_queue_intr_tx` do.

use super::memory::{read_word, write_pointer, write_word, Block};
use super::rings::{Ring, Running, RING_BYTES, SLOT_SHIFT, STRUCTURE_ALIGNMENT, TYPE_SHIFT};
use super::slots::{
    Device, DeviceError, ADD_FLAGS, ADD_SLOT, CONFIGURE_ENDPOINT, ENDPOINT_DEQUEUE, ENDPOINT_INFO, ENDPOINT_TRB_LENGTH,
    ERROR_COUNT_3, ENDPOINT_TYPE_SHIFT, HIGH_SPEED, MAX_PACKET_SHIFT, SLOT_ENTRIES_MASK, SLOT_ENTRIES_SHIFT, SLOT_STATE_WORD,
};

const INTERRUPT_OUT: u32 = 3;
const INTERRUPT_IN: u32 = 7;
/// How many packets can wait to go out on an OUT endpoint, each in its own part of the
/// buffer until the controller has read it. More than are ever sent at once.
const OUT_SLOTS: usize = 4;
/// The interval, as an exponent of 125 us, in word 0 of an endpoint context.
const INTERVAL_SHIFT: u32 = 16;
/// Full- and low-speed endpoints give their interval in 1 ms frames, 8 microframes each,
/// which Linux's `xhci_parse_frame_interval` rounds to a power of two between these.
const MICROFRAMES_PER_FRAME: u32 = 8;
const SMALLEST_FRAME_EXPONENT: u32 = 3;
const LARGEST_FRAME_EXPONENT: u32 = 10;
/// High-speed endpoints give it as an exponent already, plus one.
const LARGEST_EXPONENT: u32 = 15;
/// The largest payload per service interval, in word 4's high half: one packet, here.
const ESIT_PAYLOAD_SHIFT: u32 = 16;
/// An endpoint's device context index: twice its number, plus one going in.
const INDEX_IN: u8 = 1;
const INDEX_OUT: u8 = 0;
/// A Normal TRB, which moves data, interrupting on completion and on a short packet,
/// as a report shorter than the buffer is.
const NORMAL: u32 = 1;
const INTERRUPT_ON_SHORT_PACKET: u32 = 1 << 2;
const INTERRUPT_ON_COMPLETION: u32 = 1 << 5;
/// A transfer event's untransferred length, in its status word.
const RESIDUE_MASK: u32 = 0x00FF_FFFF;
const BUFFER_ALIGNMENT: usize = 64;
const WORD: usize = 4;
const BITS_PER_BYTE: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    In,
    Out,
}

/// What an interface's endpoint descriptor says about an interrupt endpoint.
#[derive(Clone, Copy)]
pub struct Interrupt {
    pub number: u8,
    pub direction: Direction,
    pub max_packet: u16,
    pub interval: u8,
}

impl Interrupt {
    pub const NONE: Interrupt = Interrupt { number: 0, direction: Direction::In, max_packet: 0, interval: 0 };

    /// Its device context index, which is also its doorbell target.
    pub fn index(&self) -> u8 {
        self.number * 2 + if self.direction == Direction::In { INDEX_IN } else { INDEX_OUT }
    }
}

/// An interrupt endpoint the controller knows, with its ring and a buffer: one packet's
/// for IN, and `OUT_SLOTS` for OUT, used in turn.
pub struct Endpoint {
    pub slot: u8,
    /// Its device context index, which is also its doorbell target.
    pub index: u8,
    pub max_packet: u32,
    ring: Ring,
    buffer: Block,
    /// The OUT buffer's slot the next packet goes in.
    next_slot: usize,
}

impl Endpoint {
    /// How many bytes a transfer event with `status` says arrived.
    pub fn received(&self, status: u32) -> usize {
        self.max_packet.saturating_sub(status & RESIDUE_MASK) as usize
    }

    /// Copies what arrived into `into`.
    pub fn read(&self, into: &mut [u8]) {
        for (index, byte) in into.iter_mut().enumerate() {
            let word = read_word(self.buffer.cpu + index / WORD * WORD);
            *byte = (word >> (index % WORD * BITS_PER_BYTE)) as u8;
        }
    }
}

/// The interval exponent for an endpoint descriptor's `bInterval`.
fn interval_exponent(speed: u32, interval: u8) -> u32 {
    if speed == HIGH_SPEED {
        u32::from(interval).saturating_sub(1).min(LARGEST_EXPONENT)
    } else {
        let microframes = u32::from(interval).max(1) * MICROFRAMES_PER_FRAME;
        microframes.ilog2().clamp(SMALLEST_FRAME_EXPONENT, LARGEST_FRAME_EXPONENT)
    }
}

impl Running {
    /// Adds interrupt endpoints to a device with one Configure Endpoint command, each
    /// with a new ring and a buffer, filling `into` in the same order. Its configuration
    /// must already be selected.
    pub fn configure_interrupt(&mut self, device: &Device, endpoints: &[Interrupt], into: &mut [Option<Endpoint>]) -> Result<(), DeviceError> {
        let mut built = [const { None }; super::hid::MOST_ENDPOINTS_PER_DEVICE];
        for (slot, endpoint) in built.iter_mut().zip(endpoints) {
            let ring = Ring::new(self.take(RING_BYTES, STRUCTURE_ALIGNMENT)?);
            let max_packet = u32::from(endpoint.max_packet);
            let packets = if endpoint.direction == Direction::Out { OUT_SLOTS } else { 1 };
            let buffer = self.take((max_packet as usize).next_multiple_of(WORD) * packets, BUFFER_ALIGNMENT)?;
            *slot = Some(Endpoint { slot: device.slot, index: endpoint.index(), max_packet, ring, buffer, next_slot: 0 });
        }
        let context = self.context_bytes();
        let slot_context = self.input_from_slot(device);
        let mut add = ADD_SLOT;
        let mut last = 0;
        for (endpoint, described) in built.iter().flatten().zip(endpoints) {
            add |= 1 << endpoint.index;
            last = last.max(u32::from(endpoint.index));
            let interval = described.interval;
            let at = device.input.cpu + (usize::from(endpoint.index) + 1) * context;
            write_word(at, interval_exponent(device.speed, interval) << INTERVAL_SHIFT);
            let kind = if described.direction == Direction::Out { INTERRUPT_OUT } else { INTERRUPT_IN };
            write_word(at + ENDPOINT_INFO, ERROR_COUNT_3 | kind << ENDPOINT_TYPE_SHIFT | endpoint.max_packet << MAX_PACKET_SHIFT);
            write_pointer(at + ENDPOINT_DEQUEUE, endpoint.ring.start_address());
            write_word(at + ENDPOINT_TRB_LENGTH, endpoint.max_packet << ESIT_PAYLOAD_SHIFT | endpoint.max_packet);
        }
        write_word(device.input.cpu + ADD_FLAGS, add);
        let first = read_word(slot_context) & !SLOT_ENTRIES_MASK;
        write_word(slot_context, first | last << SLOT_ENTRIES_SHIFT);
        write_word(slot_context + SLOT_STATE_WORD, 0);
        self.command_succeeding("Configure Endpoint", device.input.device, CONFIGURE_ENDPOINT << TYPE_SHIFT | u32::from(device.slot) << SLOT_SHIFT)?;
        for (slot, endpoint) in into.iter_mut().zip(built.iter_mut()) {
            *slot = endpoint.take();
        }
        Ok(())
    }

    /// Asks an endpoint for its next report: one Normal TRB into its buffer.
    pub fn queue_in(&mut self, endpoint: &mut Endpoint) {
        let control = NORMAL << TYPE_SHIFT | INTERRUPT_ON_SHORT_PACKET | INTERRUPT_ON_COMPLETION;
        endpoint.ring.push(endpoint.buffer.device, endpoint.max_packet, control);
        self.ring_doorbell(usize::from(endpoint.slot), u32::from(endpoint.index));
    }

    /// Sends `packet` on an OUT endpoint: copied into the buffer's next slot, then one
    /// Normal TRB. Its transfer event comes later. A packet longer than the endpoint's is
    /// cut short.
    pub fn queue_out(&mut self, endpoint: &mut Endpoint, packet: &[u8]) {
        let slot_bytes = (endpoint.max_packet as usize).next_multiple_of(WORD);
        let offset = endpoint.next_slot * slot_bytes;
        endpoint.next_slot = (endpoint.next_slot + 1) % OUT_SLOTS;
        let packet = &packet[..packet.len().min(endpoint.max_packet as usize)];
        for (number, chunk) in packet.chunks(WORD).enumerate() {
            let mut word = [0u8; WORD];
            word[..chunk.len()].copy_from_slice(chunk);
            write_word(endpoint.buffer.cpu + offset + number * WORD, u32::from_le_bytes(word));
        }
        let control = NORMAL << TYPE_SHIFT | INTERRUPT_ON_COMPLETION;
        endpoint.ring.push(endpoint.buffer.device + offset as u64, packet.len() as u32, control);
        self.ring_doorbell(usize::from(endpoint.slot), u32::from(endpoint.index));
    }
}
