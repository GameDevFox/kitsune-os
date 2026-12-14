//! The controller's DMA rings, one for sending and one for receiving. Each has 256
//! descriptors, which are registers rather than structures in RAM, and only the default
//! queue, number 16, is used, with all of them. The DMA sees RAM at the CPU's addresses,
//! so the CPU uses the uncached view for the buffers.

use core::ptr::{read_volatile, write_volatile};

use network::frame::MAX_FRAME_BYTES;

use super::{microseconds, wait_microseconds, Error, Ethernet, FLUSH_SETTLE_MICROSECONDS, UMAC_TX_FLUSH};
use crate::board::UNCACHED_VIEW;

const DESCRIPTOR_COUNT: u32 = 256;
const DESCRIPTOR_BYTES: usize = 12;
const DESCRIPTOR_LENGTH_STATUS: usize = 0x0;
const DESCRIPTOR_ADDRESS_LOW: usize = 0x4;
const DESCRIPTOR_ADDRESS_HIGH: usize = 0x8;
const DEFAULT_QUEUE: u32 = 16;
const RING_BYTES: usize = 0x40;

/// Where one direction's registers are: its descriptors, then each queue's registers,
/// then those for the whole direction.
struct Direction {
    descriptors: usize,
}

impl Direction {
    const fn rings(&self) -> usize {
        self.descriptors + DESCRIPTOR_COUNT as usize * DESCRIPTOR_BYTES
    }

    /// The default queue's registers.
    const fn ring(&self) -> usize {
        self.rings() + DEFAULT_QUEUE as usize * RING_BYTES
    }

    /// The registers for the whole direction, after every queue's.
    const fn dma(&self) -> usize {
        self.rings() + (DEFAULT_QUEUE as usize + 1) * RING_BYTES
    }

    const fn descriptor(&self, index: u32) -> usize {
        self.descriptors + index as usize * DESCRIPTOR_BYTES
    }
}

const RECEIVE: Direction = Direction { descriptors: 0x2000 };
const TRANSMIT: Direction = Direction { descriptors: 0x4000 };

// A queue's registers. The two directions swap some, so each pointer names the side
// that moves it: the CPU produces frames to send, and the DMA produces frames received.
const TRANSMIT_READ_POINTER: usize = 0x00;
const TRANSMIT_CONSUMER_INDEX: usize = 0x08;
const TRANSMIT_PRODUCER_INDEX: usize = 0x0C;
const TRANSMIT_FLOW_PERIOD: usize = 0x28;
const TRANSMIT_WRITE_POINTER: usize = 0x2C;
const RECEIVE_WRITE_POINTER: usize = 0x00;
const RECEIVE_PRODUCER_INDEX: usize = 0x08;
const RECEIVE_CONSUMER_INDEX: usize = 0x0C;
const RECEIVE_XON_XOFF_THRESHOLD: usize = 0x28;
const RECEIVE_READ_POINTER: usize = 0x2C;
const RING_BUFFER_SIZE: usize = 0x10;
const RING_START_ADDRESS: usize = 0x14;
const RING_END_ADDRESS: usize = 0x1C;
const RING_DONE_THRESHOLD: usize = 0x24;

// A direction's registers.
const DMA_RING_CFG: usize = 0x00;
const DMA_CTRL: usize = 0x04;
const DMA_SCB_BURST_SIZE: usize = 0x0C;
const DMA_EN: u32 = 1 << 0;
/// A queue's enable in `DMA_CTRL`, above the DMA's own.
const DMA_RING_ENABLE_SHIFT: u32 = 1;
/// The BCM2711's GENET can't burst longer than this.
const DMA_MAX_BURST: u32 = 8;
const RING_SIZE_SHIFT: u32 = 16;
/// The ring's end is given in words, as the last word of its last descriptor.
const RING_END_WORD: u32 = DESCRIPTOR_COUNT * DESCRIPTOR_BYTES as u32 / 4 - 1;
/// Each buffer's size, for both directions, as U-Boot has it.
const BUFFER_BYTES: u32 = 2048;
/// The indexes count in 16 bits, and wrap.
const INDEX_MASK: u32 = 0xFFFF;
/// When receiving pauses the sender and resumes it, in free descriptors, as U-Boot and
/// Linux set it: off at 5, on again at a sixteenth of the ring.
const XON_XOFF_THRESHOLD: u32 = 5 << 16 | DESCRIPTOR_COUNT >> 4;

// A descriptor's length and status word.
const DESCRIPTOR_LENGTH_SHIFT: u32 = 16;
const DESCRIPTOR_LENGTH_MASK: u32 = 0xFFF;
const DESCRIPTOR_START_OF_PACKET: u32 = 0x2000;
const DESCRIPTOR_END_OF_PACKET: u32 = 0x4000;
const DESCRIPTOR_APPEND_CRC: u32 = 0x0040;
/// Both drivers set every bit of the queue tag, which is for priority, and unexplained.
const DESCRIPTOR_QUEUE_TAG: u32 = 0x3F << 7;
/// A received frame's problems, as Linux's `DMA_RX_ERR_MASK` has them: a bad checksum,
/// overflow, an odd number of nibbles, too long, and an error the PHY signalled.
const DESCRIPTOR_RECEIVE_ERRORS: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0008 | 0x0010;
/// Received frames start 2 bytes into their buffer, so the IP header after the 14-byte
/// Ethernet header is word-aligned, as `RBUF_ALIGN_2B` asks.
const RECEIVE_OFFSET: usize = 2;
/// Sending one frame takes about 12 us at 1000 Mbit/s and 1.2 ms at 10.
const SEND_TIMEOUT_MICROSECONDS: u32 = 10_000;

/// RAM nothing else uses, for the frame being sent, then a buffer for each receive
/// descriptor, 512 KB in all. It sits just past the device tree slot, which `link.ld`
/// puts at 0x14000000.
const TRANSMIT_MEMORY: usize = 0x1410_0000;
const RECEIVE_MEMORY: usize = 0x1420_0000;

/// Where a direction has got to: the descriptor it uses next, and the 16-bit index the
/// CPU last handed over.
#[derive(Default)]
pub struct Position {
    descriptor: u32,
    index: u32,
}

impl Position {
    /// Starts from the index the DMA's side holds, which can't be reset.
    fn starting_at(index: u32) -> Self {
        Self { descriptor: index % DESCRIPTOR_COUNT, index: index & INDEX_MASK }
    }

    fn advance(&mut self) {
        self.descriptor = (self.descriptor + 1) % DESCRIPTOR_COUNT;
        self.index = (self.index + 1) & INDEX_MASK;
    }
}

fn receive_buffer(descriptor: u32) -> usize {
    RECEIVE_MEMORY + descriptor as usize * BUFFER_BYTES as usize
}

impl Ethernet {
    pub(super) fn stop_dma(&self) {
        self.modify(TRANSMIT.dma() + DMA_CTRL, DMA_EN, 0);
        self.modify(RECEIVE.dma() + DMA_CTRL, DMA_EN, 0);
        self.write(UMAC_TX_FLUSH, 1);
        wait_microseconds(FLUSH_SETTLE_MICROSECONDS);
        self.write(UMAC_TX_FLUSH, 0);
    }

    /// Sets up a ring's shared registers, leaving its pointers at the start.
    fn start_ring(&self, direction: &Direction, read_pointer: usize, write_pointer: usize) {
        self.write(direction.dma() + DMA_SCB_BURST_SIZE, DMA_MAX_BURST);
        self.write(direction.ring() + RING_START_ADDRESS, 0);
        self.write(direction.ring() + read_pointer, 0);
        self.write(direction.ring() + write_pointer, 0);
        self.write(direction.ring() + RING_END_ADDRESS, RING_END_WORD);
        self.write(direction.ring() + RING_BUFFER_SIZE, DESCRIPTOR_COUNT << RING_SIZE_SHIFT | BUFFER_BYTES);
        self.write(direction.dma() + DMA_RING_CFG, 1 << DEFAULT_QUEUE);
    }

    fn enable_ring(&self, direction: &Direction) {
        self.write(direction.dma() + DMA_CTRL, 1 << (DEFAULT_QUEUE + DMA_RING_ENABLE_SHIFT) | DMA_EN);
    }

    pub(super) fn start_transmit_ring(&mut self) {
        self.start_ring(&TRANSMIT, TRANSMIT_READ_POINTER, TRANSMIT_WRITE_POINTER);
        self.transmit = Position::starting_at(self.read(TRANSMIT.ring() + TRANSMIT_CONSUMER_INDEX));
        self.write(TRANSMIT.ring() + TRANSMIT_PRODUCER_INDEX, self.transmit.index);
        self.write(TRANSMIT.ring() + RING_DONE_THRESHOLD, 1);
        self.write(TRANSMIT.ring() + TRANSMIT_FLOW_PERIOD, 0);
        self.enable_ring(&TRANSMIT);
    }

    /// Points every receive descriptor at its own buffer, then lets the DMA fill them.
    pub(super) fn start_receive_ring(&mut self) {
        self.start_ring(&RECEIVE, RECEIVE_READ_POINTER, RECEIVE_WRITE_POINTER);
        self.receive = Position::starting_at(self.read(RECEIVE.ring() + RECEIVE_PRODUCER_INDEX));
        self.write(RECEIVE.ring() + RECEIVE_CONSUMER_INDEX, self.receive.index);
        self.write(RECEIVE.ring() + RECEIVE_XON_XOFF_THRESHOLD, XON_XOFF_THRESHOLD);
        for descriptor in 0..DESCRIPTOR_COUNT {
            let at = RECEIVE.descriptor(descriptor);
            self.write(at + DESCRIPTOR_ADDRESS_LOW, receive_buffer(descriptor) as u32);
            self.write(at + DESCRIPTOR_ADDRESS_HIGH, 0);
            self.write(at + DESCRIPTOR_LENGTH_STATUS, BUFFER_BYTES << DESCRIPTOR_LENGTH_SHIFT);
        }
        self.enable_ring(&RECEIVE);
    }

    /// Sends one frame, without its checksum, which the controller adds, and waits for the
    /// DMA to take it.
    pub fn send(&mut self, frame: &[u8]) -> Result<(), Error> {
        assert!(frame.len() <= MAX_FRAME_BYTES, "a frame must fit the MAC's limit");
        if self.link.is_none() {
            return Err(Error::NoLink);
        }
        for (offset, &byte) in frame.iter().enumerate() {
            // SAFETY: inside the memory set aside above, through the uncached view.
            unsafe { write_volatile((TRANSMIT_MEMORY + UNCACHED_VIEW + offset) as *mut u8, byte) };
        }
        let descriptor = TRANSMIT.descriptor(self.transmit.descriptor);
        self.write(descriptor + DESCRIPTOR_ADDRESS_LOW, TRANSMIT_MEMORY as u32);
        self.write(descriptor + DESCRIPTOR_ADDRESS_HIGH, 0);
        let length = (frame.len() as u32) << DESCRIPTOR_LENGTH_SHIFT;
        let flags = DESCRIPTOR_QUEUE_TAG | DESCRIPTOR_APPEND_CRC | DESCRIPTOR_START_OF_PACKET | DESCRIPTOR_END_OF_PACKET;
        self.write(descriptor + DESCRIPTOR_LENGTH_STATUS, length | flags);
        self.transmit.advance();
        self.write(TRANSMIT.ring() + TRANSMIT_PRODUCER_INDEX, self.transmit.index);
        let start = microseconds();
        while self.read(TRANSMIT.ring() + TRANSMIT_CONSUMER_INDEX) & INDEX_MASK != self.transmit.index {
            if microseconds().wrapping_sub(start) > SEND_TIMEOUT_MICROSECONDS {
                return Err(Error::SendTimeout);
            }
        }
        Ok(())
    }

    /// Copies the oldest frame received into `frame`, without its checksum, and returns
    /// its length, or `None` if nothing is waiting. Frames received with errors, or longer
    /// than `frame`, are dropped, and give `Some(0)` so the caller can count them.
    pub fn receive(&mut self, frame: &mut [u8]) -> Option<usize> {
        let produced = self.read(RECEIVE.ring() + RECEIVE_PRODUCER_INDEX) & INDEX_MASK;
        if produced == self.receive.index {
            return None;
        }
        let status = self.read(RECEIVE.descriptor(self.receive.descriptor) + DESCRIPTOR_LENGTH_STATUS);
        let length = (status >> DESCRIPTOR_LENGTH_SHIFT & DESCRIPTOR_LENGTH_MASK) as usize;
        let whole = status & (DESCRIPTOR_START_OF_PACKET | DESCRIPTOR_END_OF_PACKET) == DESCRIPTOR_START_OF_PACKET | DESCRIPTOR_END_OF_PACKET;
        let length = length.saturating_sub(RECEIVE_OFFSET);
        let usable = whole && status & DESCRIPTOR_RECEIVE_ERRORS == 0 && length <= frame.len();
        let copied = if usable {
            let buffer = receive_buffer(self.receive.descriptor) + UNCACHED_VIEW + RECEIVE_OFFSET;
            for (offset, byte) in frame[..length].iter_mut().enumerate() {
                // SAFETY: inside this descriptor's buffer, through the uncached view.
                *byte = unsafe { read_volatile((buffer + offset) as *const u8) };
            }
            length
        } else {
            0
        };
        // Hands the buffer back to the DMA.
        self.receive.advance();
        self.write(RECEIVE.ring() + RECEIVE_CONSUMER_INDEX, self.receive.index);
        Some(copied)
    }
}
