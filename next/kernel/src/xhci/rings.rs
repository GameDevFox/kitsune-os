//! What the controller reads and writes in RAM, and starting it: the device context array,
//! scratchpad pages, the command ring and the event ring, from the xHCI specification's
//! section 4.2. The controller reaches this memory over PCIe, not through the CPU's
//! cache, so the CPU only uses it through an uncached view.

use core::ptr::write_volatile;

use super::set_aside::SetAside;
use super::memory::{read_word, write_pointer, write_word, Block, DmaMemory, HIGH_WORD_SHIFT, LOW_WORD_MASK, WORD};
use super::{Xhci, HALTED, RUN, USB_COMMAND, USB_STATUS};
use crate::{arch, board};

/// HCSPARAMS2: how many scratchpad pages the controller wants, split in two fields.
const STRUCTURAL_PARAMETERS_2: usize = 0x08;
const SCRATCHPAD_HIGH_SHIFT: u32 = 21;
const SCRATCHPAD_LOW_SHIFT: u32 = 27;
const SCRATCHPAD_FIELD_MASK: u32 = 0x1F;
const SCRATCHPAD_HIGH_BITS: u32 = 5;
/// Where the doorbells and the runtime registers are, from the capability registers.
const DOORBELL_OFFSET: usize = 0x14;
const RUNTIME_OFFSET: usize = 0x18;
const DOORBELL_ALIGNMENT_MASK: u32 = !0x3;
const RUNTIME_ALIGNMENT_MASK: u32 = !0x1F;
/// Doorbell 0 is the controller's own, for commands, and 0 is what to write to it.
const COMMAND_DOORBELL: usize = 0;
const COMMAND_DOORBELL_TARGET: u32 = 0;
/// How long to wait for a command's or a transfer's event. Linux gives commands 5 s
/// (`XHCI_CMD_DEFAULT_TIMEOUT`); this controller takes about 5 ms even for a No Op.
const EVENT_WAIT_MICROSECONDS: u32 = 2_000_000;

/// Operational registers.
const PAGE_SIZE: usize = 0x08;
const PAGE_SIZE_MASK: u32 = 0xFFFF;
const PAGE_SIZE_UNIT_LOG2: u32 = 12;
const COMMAND_RING_CONTROL: usize = 0x18;
const RING_CYCLE_STATE: u64 = 1 << 0;
const CONTEXT_ARRAY_POINTER: usize = 0x30;
const CONFIGURE: usize = 0x38;
const HOST_SYSTEM_ERROR: u32 = 1 << 2;

/// Interrupter 0, in the runtime registers. Nothing interrupts: the kernel polls.
const INTERRUPTER_0: usize = 0x20;
const EVENT_SEGMENT_COUNT: usize = 0x08;
const EVENT_SEGMENT_TABLE: usize = 0x10;
const EVENT_DEQUEUE: usize = 0x18;
/// Written with a 1 to tell the controller the kernel has caught up with the events.
const EVENT_HANDLER_BUSY: u64 = 1 << 3;

/// A TRB is four words: a 64-bit parameter, status, then control, whose bit 0 is the
/// cycle bit that says whose turn the TRB is.
const TRB_BYTES: usize = 16;
const PARAMETER: usize = 0;
const STATUS: usize = 8;
const CONTROL: usize = 12;
const CYCLE: u32 = 1 << 0;
const TOGGLE_CYCLE: u32 = 1 << 1;
pub(super) const TYPE_SHIFT: u32 = 10;
const TYPE_MASK: u32 = 0x3F;
/// Where an event, or a command for a slot, keeps the slot's number.
pub(super) const SLOT_SHIFT: u32 = 24;
/// Where a transfer event keeps its endpoint's device context index.
const ENDPOINT_SHIFT: u32 = 16;
const ENDPOINT_MASK: u32 = 0x1F;
const LINK: u32 = 6;
const NO_OP_COMMAND: u32 = 23;
pub const COMMAND_COMPLETION: u32 = 33;
pub const PORT_STATUS_CHANGE: u32 = 34;
const COMPLETION_CODE_SHIFT: u32 = 24;
pub const SUCCESS: u32 = 1;

/// One 4 KB segment per ring. The VL805 reads past the end of a segment
/// (`XHCI_TRB_OVERFETCH` in Linux), so each gets an empty one after it, as Linux does.
const RING_TRBS: usize = 256;
const SEGMENT_BYTES: usize = RING_TRBS * TRB_BYTES;
const OVERFETCH_PADDING: usize = SEGMENT_BYTES;
/// What a ring takes from the memory, with the padding.
pub(super) const RING_BYTES: usize = SEGMENT_BYTES + OVERFETCH_PADDING;
/// The spec's alignments: 64 bytes for rings, contexts and the segment table.
pub(super) const STRUCTURE_ALIGNMENT: usize = 64;
pub(super) const POINTER_BYTES: usize = 8;
/// An event ring segment table entry: base address, then the segment's size in TRBs.
const SEGMENT_TABLE_ENTRY_BYTES: usize = 16;
const SEGMENT_TABLE_SIZE: usize = 8;

const START_WAIT_MICROSECONDS: u32 = 100_000;

/// A ring the kernel puts TRBs on, for commands or an endpoint's transfers. Its last TRB
/// links back to the start.
pub(super) struct Ring {
    block: Block,
    enqueue: usize,
    cycle: u32,
}

/// A TRB written with the wrong cycle bit, so the controller stops at it until `release`
/// flips it: how a transfer of several TRBs is put on a ring without the controller
/// seeing part of it, as Linux's `giveback_first_trb` does.
pub(super) struct Held {
    control: usize,
    value: u32,
}

impl Ring {
    pub(super) fn new(block: Block) -> Self {
        let link = block.cpu + (RING_TRBS - 1) * TRB_BYTES;
        write_pointer(link + PARAMETER, block.device);
        write_word(link + CONTROL, LINK << TYPE_SHIFT | TOGGLE_CYCLE);
        Self { block, enqueue: 0, cycle: CYCLE }
    }

    /// Where the controller finds the ring, with the cycle bit it starts with, as an
    /// endpoint context's dequeue pointer wants it.
    pub(super) fn start_address(&self) -> u64 {
        self.block.device | u64::from(CYCLE)
    }

    /// Puts a TRB on the ring, its control word last, and returns the address the
    /// controller knows it by, which its event will carry.
    pub(super) fn push(&mut self, parameter: u64, status: u32, control: u32) -> u64 {
        self.write(parameter, status, control, self.cycle)
    }

    /// The same, but held back until `release`.
    pub(super) fn push_held(&mut self, parameter: u64, status: u32, control: u32) -> Held {
        let control_word = self.block.cpu + self.enqueue * TRB_BYTES + CONTROL;
        let value = control & !CYCLE | self.cycle;
        self.write(parameter, status, control, self.cycle ^ CYCLE);
        Held { control: control_word, value }
    }

    pub(super) fn release(held: Held) {
        arch::barrier();
        write_word(held.control, held.value);
    }

    fn write(&mut self, parameter: u64, status: u32, control: u32, cycle: u32) -> u64 {
        let at = self.block.cpu + self.enqueue * TRB_BYTES;
        write_pointer(at + PARAMETER, parameter);
        write_word(at + STATUS, status);
        write_word(at + CONTROL, control & !CYCLE | cycle);
        let address = self.block.device + (self.enqueue * TRB_BYTES) as u64;
        self.enqueue += 1;
        if self.enqueue == RING_TRBS - 1 {
            let link = self.block.cpu + self.enqueue * TRB_BYTES;
            write_word(link + CONTROL, LINK << TYPE_SHIFT | TOGGLE_CYCLE | self.cycle);
            self.cycle ^= CYCLE;
            self.enqueue = 0;
        }
        address
    }
}

/// The ring the controller puts events on, which the kernel reads.
struct EventRing {
    block: Block,
    dequeue: usize,
    cycle: u32,
}

#[derive(Clone, Copy)]
pub struct Event {
    pub kind: u32,
    pub parameter: u64,
    pub status: u32,
    /// The slot a command completion or transfer event is about, 0 for none.
    pub slot: u8,
    /// The device context index of a transfer event's endpoint.
    pub endpoint: u8,
}

impl Event {
    pub fn completion_code(&self) -> u32 {
        self.status >> COMPLETION_CODE_SHIFT
    }
}

impl EventRing {
    /// The next event, if the controller has written one.
    fn next(&mut self) -> Option<Event> {
        let at = self.block.cpu + self.dequeue * TRB_BYTES;
        let control = read_word(at + CONTROL);
        if control & CYCLE != self.cycle {
            return None;
        }
        let parameter = u64::from(read_word(at + PARAMETER)) | u64::from(read_word(at + PARAMETER + WORD)) << HIGH_WORD_SHIFT;
        let event = Event {
            kind: (control >> TYPE_SHIFT) & TYPE_MASK,
            parameter,
            status: read_word(at + STATUS),
            slot: (control >> SLOT_SHIFT) as u8,
            endpoint: ((control >> ENDPOINT_SHIFT) & ENDPOINT_MASK) as u8,
        };
        self.dequeue += 1;
        if self.dequeue == RING_TRBS {
            self.dequeue = 0;
            self.cycle ^= CYCLE;
        }
        Some(event)
    }

    fn dequeue_address(&self) -> u64 {
        self.block.device + (self.dequeue * TRB_BYTES) as u64
    }
}

/// A controller that's running, with its rings, its device context array, and what's
/// left of its memory, for the slots still to come.
pub struct Running {
    pub(super) xhci: Xhci,
    commands: Ring,
    events: EventRing,
    pub(super) memory: DmaMemory,
    pub(super) contexts: Block,
    set_aside: SetAside,
}

#[derive(Debug)]
pub enum StartError {
    /// It must be halted and ready, as after a reset.
    NotHalted,
    /// The memory was too small, as the scratchpad pages it asked for may be.
    OutOfMemory { scratchpad_pages: u32 },
    /// It didn't start running in time, with its status register.
    NeverRan { status: u32 },
}

impl Xhci {
    fn write(&self, offset: usize, value: u32) {
        // SAFETY: the caller of `Xhci::new` vouched for these registers.
        unsafe { write_volatile((self.base + offset) as *mut u32, value) };
    }

    fn write_operational_pointer(&self, offset: usize, value: u64) {
        self.write_operational(offset, (value & LOW_WORD_MASK) as u32);
        self.write_operational(offset + WORD, (value >> HIGH_WORD_SHIFT) as u32);
    }

    fn interrupter_0(&self) -> usize {
        (self.read(RUNTIME_OFFSET) & RUNTIME_ALIGNMENT_MASK) as usize + INTERRUPTER_0
    }

    fn write_pointer_register(&self, offset: usize, value: u64) {
        self.write(offset, (value & LOW_WORD_MASK) as u32);
        self.write(offset + WORD, (value >> HIGH_WORD_SHIFT) as u32);
    }

    /// How many scratchpad pages it wants, and how big a page is.
    pub fn scratchpad(&self) -> (u32, usize) {
        let parameters = self.read(STRUCTURAL_PARAMETERS_2);
        let high = (parameters >> SCRATCHPAD_HIGH_SHIFT) & SCRATCHPAD_FIELD_MASK;
        let low = (parameters >> SCRATCHPAD_LOW_SHIFT) & SCRATCHPAD_FIELD_MASK;
        let page_log2 = (self.operational(PAGE_SIZE) & PAGE_SIZE_MASK).trailing_zeros() + PAGE_SIZE_UNIT_LOG2;
        (high << SCRATCHPAD_HIGH_BITS | low, 1 << page_log2)
    }

    /// Sets up its memory and starts it, as section 4.2 lays out: slots, the device
    /// context array with any scratchpad pages, the command ring, the event ring, then
    /// the run bit. Call it after `reset`.
    pub fn start(&self, mut memory: DmaMemory) -> Result<Running, StartError> {
        let status = self.operational(USB_STATUS);
        if status & HALTED == 0 || status & super::NOT_READY != 0 {
            return Err(StartError::NotHalted);
        }
        let slots = self.capabilities().slots;
        let (scratchpad_pages, page_bytes) = self.scratchpad();
        let out_of_memory = || StartError::OutOfMemory { scratchpad_pages };
        self.write_operational(CONFIGURE, u32::from(slots));

        // Entry 0 of the context array points to the scratchpad list, if any; the rest
        // are one per slot, for later.
        let contexts = memory.take((usize::from(slots) + 1) * POINTER_BYTES, STRUCTURE_ALIGNMENT).ok_or_else(out_of_memory)?;
        if scratchpad_pages > 0 {
            let list = memory.take(scratchpad_pages as usize * POINTER_BYTES, STRUCTURE_ALIGNMENT).ok_or_else(out_of_memory)?;
            for index in 0..scratchpad_pages as usize {
                let page = memory.take(page_bytes, page_bytes).ok_or_else(out_of_memory)?;
                write_pointer(list.cpu + index * POINTER_BYTES, page.device);
            }
            write_pointer(contexts.cpu, list.device);
        }
        self.write_operational_pointer(CONTEXT_ARRAY_POINTER, contexts.device);

        let command_block = memory.take(RING_BYTES, STRUCTURE_ALIGNMENT).ok_or_else(out_of_memory)?;
        let commands = Ring::new(command_block);
        self.write_operational_pointer(COMMAND_RING_CONTROL, command_block.device | RING_CYCLE_STATE);

        let event_block = memory.take(RING_BYTES, STRUCTURE_ALIGNMENT).ok_or_else(out_of_memory)?;
        let table = memory.take(SEGMENT_TABLE_ENTRY_BYTES, STRUCTURE_ALIGNMENT).ok_or_else(out_of_memory)?;
        write_pointer(table.cpu, event_block.device);
        write_word(table.cpu + SEGMENT_TABLE_SIZE, RING_TRBS as u32);
        let events = EventRing { block: event_block, dequeue: 0, cycle: CYCLE };
        let interrupter = self.interrupter_0();
        // The spec's order: the table's size, the dequeue pointer, then its address.
        self.write(interrupter + EVENT_SEGMENT_COUNT, 1);
        self.write_pointer_register(interrupter + EVENT_DEQUEUE, event_block.device);
        arch::barrier();
        self.write_pointer_register(interrupter + EVENT_SEGMENT_TABLE, table.device);

        arch::barrier();
        self.write_operational(USB_COMMAND, self.operational(USB_COMMAND) | RUN);
        let start = board::microseconds();
        while self.operational(USB_STATUS) & HALTED != 0 {
            if board::microseconds().wrapping_sub(start) > START_WAIT_MICROSECONDS {
                return Err(StartError::NeverRan { status: self.operational(USB_STATUS) });
            }
        }
        Ok(Running { xhci: *self, commands, events, memory, contexts, set_aside: SetAside::new() })
    }
}

impl Running {
    /// Tells the controller there's work: doorbell 0 for commands, or a slot's, with the
    /// endpoint it's for as the target.
    pub(super) fn ring_doorbell(&self, doorbell: usize, target: u32) {
        arch::barrier();
        let doorbells = (self.xhci.read(DOORBELL_OFFSET) & DOORBELL_ALIGNMENT_MASK) as usize;
        self.xhci.write(doorbells + doorbell * WORD, target);
    }

    /// Sends a No Op command, which does nothing but complete. Returns its address, which
    /// its completion event carries.
    pub fn send_no_op(&mut self) -> u64 {
        let address = self.commands.push(0, 0, NO_OP_COMMAND << TYPE_SHIFT);
        self.ring_doorbell(COMMAND_DOORBELL, COMMAND_DOORBELL_TARGET);
        address
    }

    /// Sends a command and waits for its completion event, which it returns. Other events
    /// that arrive meanwhile are dropped: nothing needs them yet.
    pub(super) fn command(&mut self, parameter: u64, control: u32) -> Option<Event> {
        let sent = self.commands.push(parameter, 0, control);
        self.ring_doorbell(COMMAND_DOORBELL, COMMAND_DOORBELL_TARGET);
        self.wait_for(|event| event.kind == COMMAND_COMPLETION && event.parameter == sent)
    }

    /// Waits for an event `wanted` picks, up to the event wait. The others are kept for
    /// `next_event`, such as a keyboard's report arriving during a command.
    pub(super) fn wait_for(&mut self, wanted: impl Fn(&Event) -> bool) -> Option<Event> {
        let start = board::microseconds();
        while board::microseconds().wrapping_sub(start) < EVENT_WAIT_MICROSECONDS {
            let Some(event) = self.read_event() else { continue };
            if wanted(&event) {
                return Some(event);
            }
            if let Err(event) = self.set_aside.keep(event) {
                println!("xHCI: dropped an event, with too many set aside: type {}, slot {}, code {}.", event.kind, event.slot, event.completion_code());
            }
        }
        None
    }

    /// The next event: any set aside while waiting first, then the event ring's.
    pub fn next_event(&mut self) -> Option<Event> {
        self.set_aside.take().or_else(|| self.read_event())
    }

    /// The event ring's next event, if there is one, telling the controller it's been read.
    fn read_event(&mut self) -> Option<Event> {
        let event = self.events.next()?;
        let interrupter = self.xhci.interrupter_0();
        self.xhci.write_pointer_register(interrupter + EVENT_DEQUEUE, self.events.dequeue_address() | EVENT_HANDLER_BUSY);
        Some(event)
    }

    /// Whether the controller has stopped on a host system error, as a bad DMA address
    /// would make it.
    pub fn system_error(&self) -> bool {
        self.xhci.operational(USB_STATUS) & HOST_SYSTEM_ERROR != 0
    }

    /// Stops it, leaving it halted. Returns whether it halted in time.
    pub fn stop(self) -> bool {
        self.xhci.write_operational(USB_COMMAND, self.xhci.operational(USB_COMMAND) & !RUN);
        let start = board::microseconds();
        while self.xhci.operational(USB_STATUS) & HALTED == 0 {
            if board::microseconds().wrapping_sub(start) > START_WAIT_MICROSECONDS {
                return false;
            }
        }
        true
    }
}
