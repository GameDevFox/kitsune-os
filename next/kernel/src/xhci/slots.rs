//! Devices on the controller: a slot for each, its USB address, and control transfers on
//! its endpoint 0, as the xHCI specification's section 4.3 lays out. Context layouts are
//! from Linux's `xhci.h`.

use super::memory::{read_word, write_pointer, write_word, Block};
use super::rings::{Ring, Running, POINTER_BYTES, RING_BYTES, SLOT_SHIFT, STRUCTURE_ALIGNMENT, SUCCESS, TYPE_SHIFT};
use super::CAPABILITY_PARAMETERS_1;
use crate::board;

const ENABLE_SLOT: u32 = 9;
const DISABLE_SLOT: u32 = 10;
const ADDRESS_DEVICE: u32 = 11;
pub(super) const CONFIGURE_ENDPOINT: u32 = 12;
const EVALUATE_CONTEXT: u32 = 13;
const SETUP_STAGE: u32 = 2;
const DATA_STAGE: u32 = 3;
const STATUS_STAGE: u32 = 4;
pub const TRANSFER_EVENT: u32 = 32;
/// A transfer that moved less than asked, which is fine for a descriptor or a report.
pub(super) const SHORT_PACKET: u32 = 13;

/// HCCPARAMS1 bit 2: contexts are 64 bytes rather than 32.
const LARGE_CONTEXTS: u32 = 1 << 2;
const SMALL_CONTEXT_BYTES: usize = 32;
const LARGE_CONTEXT_BYTES: usize = 64;
/// A device context is the slot context and 31 endpoint contexts. An input context has an
/// input control context in front.
const CONTEXTS_PER_DEVICE: usize = 32;
/// In an input context, endpoint 0's context comes third: after the input control
/// context and the slot context.
const INPUT_ENDPOINT_0: usize = 2;

/// The input control context's add flags, in its second word: bit 0 the slot, bit 1
/// endpoint 0.
pub(super) const ADD_FLAGS: usize = 4;
pub(super) const ADD_SLOT: u32 = 1 << 0;
const ADD_ENDPOINT_0: u32 = 1 << 1;

/// The slot context: the route string, speed, entries, and whether it's a hub with several
/// translators, in word 0; the root hub port, and a hub's port count, in word 1; the
/// transaction translator a full- or low-speed device behind a high-speed hub goes
/// through, and a hub's think time, in word 2; and the device's address and the slot's
/// state in word 3.
const MULTIPLE_TRANSLATORS: u32 = 1 << 25;
const HUB: u32 = 1 << 26;
const HUB_PORTS_SHIFT: u32 = 24;
const SLOT_TRANSLATOR: usize = 8;
const TRANSLATOR_PORT_SHIFT: u32 = 8;
const THINK_TIME_SHIFT: u32 = 16;
const THINK_TIME_MASK: u32 = 0x3 << THINK_TIME_SHIFT;
pub(super) const SLOT_ENTRIES_SHIFT: u32 = 27;
pub(super) const SLOT_ENTRIES_MASK: u32 = 0x1F << SLOT_ENTRIES_SHIFT;
const ONE_ENTRY: u32 = 1;
const SLOT_SPEED_SHIFT: u32 = 20;
const SLOT_PORT: usize = 4;
const SLOT_PORT_SHIFT: u32 = 16;
pub(super) const SLOT_STATE_WORD: usize = 12;
const DEVICE_ADDRESS_MASK: u32 = 0xFF;
const SLOT_STATE_SHIFT: u32 = 27;

/// An endpoint context: error count, type and maximum packet size in word 1, the
/// transfer ring in words 2 and 3, and the average TRB length in word 4.
pub(super) const ENDPOINT_INFO: usize = 4;
pub(super) const ERROR_COUNT_3: u32 = 3 << 1;
pub(super) const ENDPOINT_TYPE_SHIFT: u32 = 3;
const CONTROL_ENDPOINT: u32 = 4;
pub(super) const MAX_PACKET_SHIFT: u32 = 16;
const MAX_PACKET_MASK: u32 = 0xFFFF << MAX_PACKET_SHIFT;
pub(super) const ENDPOINT_DEQUEUE: usize = 8;
pub(super) const ENDPOINT_TRB_LENGTH: usize = 16;
/// What Linux puts for endpoint 0, a setup packet's size.
const CONTROL_AVERAGE_TRB_LENGTH: u32 = 8;

/// The port speed IDs a slot context takes, as `PORTSC` reports them.
pub const FULL_SPEED: u32 = 1;
pub const LOW_SPEED: u32 = 2;
pub const HIGH_SPEED: u32 = 3;
/// Endpoint 0's maximum packet size for a high-speed device, fixed by USB 2.0, and the
/// size every full- or low-speed device supports, used until its device descriptor says.
const HIGH_SPEED_CONTROL_PACKET: u32 = 64;
const SMALLEST_CONTROL_PACKET: u32 = 8;
/// Endpoint 0's doorbell target: its device context index.
const ENDPOINT_0_TARGET: u32 = 1;

/// A setup TRB carries its 8-byte request inline (IDT), and says whether there's data and
/// which way it goes.
const IMMEDIATE_DATA: u32 = 1 << 6;
const SETUP_PACKET_BYTES: u32 = 8;
const TRANSFER_TYPE_NONE: u32 = 0;
const TRANSFER_TYPE_OUT: u32 = 2 << 16;
const TRANSFER_TYPE_IN: u32 = 3 << 16;
const DIRECTION_IN: u32 = 1 << 16;
const INTERRUPT_ON_COMPLETION: u32 = 1 << 5;
/// A setup packet, USB 2.0 section 9.3: request type, request, then 16-bit value, index
/// and length.
const REQUEST_SHIFT: u32 = 8;
const VALUE_SHIFT: u32 = 16;
const INDEX_SHIFT: u32 = 32;
const LENGTH_SHIFT: u32 = 48;
/// Bit 7 of the request type: the data goes from the device to the host.
const DEVICE_TO_HOST_BIT: u8 = 0x80;
/// A standard request to the device, data in, and GET_DESCRIPTOR, whose value holds the
/// descriptor's type in its high byte.
const STANDARD_DEVICE_IN: u8 = 0x80;
const GET_DESCRIPTOR: u8 = 6;
/// The configuration descriptor's first 9 bytes, USB 2.0 section 9.6.3, hold the value
/// SET_CONFIGURATION takes.
const CONFIGURATION_DESCRIPTOR: u8 = 2;
const CONFIGURATION_HEADER_BYTES: usize = 9;
const CONFIGURATION_VALUE_AT: usize = 5;
const STANDARD_DEVICE_OUT: u8 = 0x00;
const SET_CONFIGURATION: u8 = 9;
const DESCRIPTOR_TYPE_SHIFT: u16 = 8;
/// Each device's one buffer for control transfers' data, reused by every transfer.
const CONTROL_BUFFER_BYTES: usize = 1024;
const BUFFER_ALIGNMENT: usize = 64;
const WORD: usize = 4;
const BITS_PER_BYTE: usize = 8;

#[derive(Debug)]
pub enum DeviceError {
    /// The controller's answer to a command or transfer, other than success, or `None`
    /// if none came in time, with the command's name.
    Command { name: &'static str, code: Option<u32> },
    Transfer { code: Option<u32> },
    OutOfMemory,
    /// Only high-speed devices are set up so far.
    UnsupportedSpeed { speed: u32 },
}

/// A device with an address, the ring for its endpoint 0, a buffer for its control
/// transfers, and its contexts.
pub struct Device {
    pub slot: u8,
    pub address: u8,
    /// The slot's state, 2 once addressed.
    pub state: u32,
    /// Endpoint 0's maximum packet size, as the controller has it.
    pub control_packet: u32,
    /// Its speed, as a port speed ID.
    pub speed: u32,
    endpoint_0: Ring,
    buffer: Block,
    pub(super) input: Block,
    pub(super) output: Block,
}

/// Where a device is: the root hub port it's under, its speed as a port speed ID, its
/// route string through hubs (0 on a root port), and, for a full- or low-speed device
/// behind a high-speed hub, that hub's slot and the port it's on.
pub struct Attachment {
    pub root_port: u8,
    pub speed: u32,
    pub route: u32,
    pub translator: Option<(u8, u8)>,
}

/// A control request's setup packet, apart from its length, which the transfer sets.
pub struct Request {
    pub request_type: u8,
    pub request: u8,
    pub value: u16,
    pub index: u16,
}

impl Running {
    pub(super) fn context_bytes(&self) -> usize {
        if self.xhci.read(CAPABILITY_PARAMETERS_1) & LARGE_CONTEXTS != 0 { LARGE_CONTEXT_BYTES } else { SMALL_CONTEXT_BYTES }
    }

    pub(super) fn take(&mut self, bytes: usize, alignment: usize) -> Result<Block, DeviceError> {
        self.memory.take(bytes, alignment).ok_or(DeviceError::OutOfMemory)
    }

    pub(super) fn command_succeeding(&mut self, name: &'static str, parameter: u64, control: u32) -> Result<u8, DeviceError> {
        let start = board::microseconds();
        let event = self.command(parameter, control);
        println!("xHCI: {name}: {} after {} us.", if event.is_some() { "answered" } else { "no answer" }, board::microseconds().wrapping_sub(start));
        let event = event.ok_or(DeviceError::Command { name, code: None })?;
        if event.completion_code() != SUCCESS {
            return Err(DeviceError::Command { name, code: Some(event.completion_code()) });
        }
        Ok(event.slot)
    }

    /// Asks the controller for a slot, and gives the device `attachment` describes an
    /// address, as Linux's `xhci_setup_device` and `xhci_setup_addressable_virt_dev` do: an
    /// output context in the context array, and an input context adding the slot and
    /// endpoint 0, with a new transfer ring. Both contexts stay with the device, for later
    /// commands about it.
    pub fn address_device(&mut self, attachment: &Attachment) -> Result<Device, DeviceError> {
        let control_packet = match attachment.speed {
            HIGH_SPEED => HIGH_SPEED_CONTROL_PACKET,
            FULL_SPEED | LOW_SPEED => SMALLEST_CONTROL_PACKET,
            speed => return Err(DeviceError::UnsupportedSpeed { speed }),
        };
        let slot = self.command_succeeding("Enable Slot", 0, ENABLE_SLOT << TYPE_SHIFT)?;
        let context = self.context_bytes();
        let output = self.take(CONTEXTS_PER_DEVICE * context, STRUCTURE_ALIGNMENT)?;
        let input = self.take((CONTEXTS_PER_DEVICE + 1) * context, STRUCTURE_ALIGNMENT)?;
        let ring_block = self.take(RING_BYTES, STRUCTURE_ALIGNMENT)?;
        let endpoint_0 = Ring::new(ring_block);
        let buffer = self.take(CONTROL_BUFFER_BYTES, BUFFER_ALIGNMENT)?;
        write_pointer(self.contexts.cpu + usize::from(slot) * POINTER_BYTES, output.device);

        write_word(input.cpu + ADD_FLAGS, ADD_SLOT | ADD_ENDPOINT_0);
        let slot_context = input.cpu + context;
        write_word(slot_context, ONE_ENTRY << SLOT_ENTRIES_SHIFT | attachment.speed << SLOT_SPEED_SHIFT | attachment.route);
        write_word(slot_context + SLOT_PORT, u32::from(attachment.root_port) << SLOT_PORT_SHIFT);
        if let Some((hub_slot, hub_port)) = attachment.translator {
            write_word(slot_context + SLOT_TRANSLATOR, u32::from(hub_slot) | u32::from(hub_port) << TRANSLATOR_PORT_SHIFT);
        }
        let endpoint_context = input.cpu + INPUT_ENDPOINT_0 * context;
        write_word(
            endpoint_context + ENDPOINT_INFO,
            ERROR_COUNT_3 | CONTROL_ENDPOINT << ENDPOINT_TYPE_SHIFT | control_packet << MAX_PACKET_SHIFT,
        );
        write_pointer(endpoint_context + ENDPOINT_DEQUEUE, endpoint_0.start_address());
        write_word(endpoint_context + ENDPOINT_TRB_LENGTH, CONTROL_AVERAGE_TRB_LENGTH);

        if let Err(error) = self.command_succeeding("Address Device", input.device, ADDRESS_DEVICE << TYPE_SHIFT | u32::from(slot) << SLOT_SHIFT) {
            // Give the slot back, as a device that doesn't answer may be tried again, and
            // there are only so many. Its memory stays taken, as nothing is ever given back.
            let _ = self.disable_slot(slot);
            return Err(error);
        }
        let state = read_word(output.cpu + SLOT_STATE_WORD);
        Ok(Device {
            slot,
            address: (state & DEVICE_ADDRESS_MASK) as u8,
            state: state >> SLOT_STATE_SHIFT,
            control_packet,
            speed: attachment.speed,
            endpoint_0,
            buffer,
            input,
            output,
        })
    }

    /// Gives a slot back to the controller, for a device that's gone or never answered.
    /// The memory its device took stays taken, as nothing in USB's memory is given back.
    pub fn disable_slot(&mut self, slot: u8) -> Result<(), DeviceError> {
        self.command_succeeding("Disable Slot", 0, DISABLE_SLOT << TYPE_SHIFT | u32::from(slot) << SLOT_SHIFT)?;
        write_pointer(self.contexts.cpu + usize::from(slot) * POINTER_BYTES, 0);
        Ok(())
    }

    /// Zeroes a device's input context, then copies its slot context from the output
    /// context into it, as the start of a command that changes the slot. Returns where
    /// the input's slot context is.
    pub(super) fn input_from_slot(&self, device: &Device) -> usize {
        let context = self.context_bytes();
        for offset in (0..(CONTEXTS_PER_DEVICE + 1) * context).step_by(WORD) {
            write_word(device.input.cpu + offset, 0);
        }
        let slot_context = device.input.cpu + context;
        for offset in (0..context).step_by(WORD) {
            write_word(slot_context + offset, read_word(device.output.cpu + offset));
        }
        slot_context
    }

    /// Tells the controller a device is a hub, with `ports` ports and a transaction
    /// translator taking `think_time` (0 to 3, as its hub descriptor says), as Linux's
    /// `xhci_update_hub_device` does with Configure Endpoint: only needed before
    /// addressing what's behind it.
    pub fn make_hub(&mut self, device: &Device, ports: u8, think_time: u32, multiple_translators: bool) -> Result<(), DeviceError> {
        let slot_context = self.input_from_slot(device);
        write_word(device.input.cpu + ADD_FLAGS, ADD_SLOT);
        let mut first = read_word(slot_context) | HUB;
        if multiple_translators {
            first |= MULTIPLE_TRANSLATORS;
        } else {
            first &= !MULTIPLE_TRANSLATORS;
        }
        write_word(slot_context, first);
        write_word(slot_context + SLOT_PORT, read_word(slot_context + SLOT_PORT) | u32::from(ports) << HUB_PORTS_SHIFT);
        let translator = read_word(slot_context + SLOT_TRANSLATOR) & !THINK_TIME_MASK;
        write_word(slot_context + SLOT_TRANSLATOR, translator | (think_time << THINK_TIME_SHIFT & THINK_TIME_MASK));
        write_word(slot_context + SLOT_STATE_WORD, 0);
        self.command_succeeding("Configure Endpoint", device.input.device, CONFIGURE_ENDPOINT << TYPE_SHIFT | u32::from(device.slot) << SLOT_SHIFT)?;
        Ok(())
    }

    /// Sets endpoint 0's maximum packet size, once the device descriptor's first 8 bytes
    /// have said it, as Linux's `xhci_check_maxpacket` does with Evaluate Context.
    pub fn set_control_packet(&mut self, device: &mut Device, bytes: u32) -> Result<(), DeviceError> {
        self.input_from_slot(device);
        write_word(device.input.cpu + ADD_FLAGS, ADD_ENDPOINT_0);
        let context = self.context_bytes();
        let input_endpoint = device.input.cpu + INPUT_ENDPOINT_0 * context;
        let output_endpoint = device.output.cpu + context;
        for offset in (0..context).step_by(WORD) {
            write_word(input_endpoint + offset, read_word(output_endpoint + offset));
        }
        let info = read_word(input_endpoint + ENDPOINT_INFO) & !MAX_PACKET_MASK;
        write_word(input_endpoint + ENDPOINT_INFO, info | bytes << MAX_PACKET_SHIFT);
        self.command_succeeding("Evaluate Context", device.input.device, EVALUATE_CONTEXT << TYPE_SHIFT | u32::from(device.slot) << SLOT_SHIFT)?;
        device.control_packet = bytes;
        Ok(())
    }

    /// Puts a control transfer on endpoint 0 and waits for it: a setup TRB with the request
    /// inline, a data TRB if `length` isn't 0, and a status TRB, the first held back until
    /// the rest are written. The status stage goes the other way from the data, and IN
    /// when there's none, as Linux's `xhci_queue_ctrl_tx` does.
    fn control(&mut self, device: &mut Device, request: Request, length: usize) -> Result<(), DeviceError> {
        if length > CONTROL_BUFFER_BYTES {
            return Err(DeviceError::OutOfMemory);
        }
        let device_to_host = request.request_type & DEVICE_TO_HOST_BIT != 0;
        let setup = u64::from(request.request_type)
            | u64::from(request.request) << REQUEST_SHIFT
            | u64::from(request.value) << VALUE_SHIFT
            | u64::from(request.index) << INDEX_SHIFT
            | (length as u64) << LENGTH_SHIFT;
        let transfer_type = match (length, device_to_host) {
            (0, _) => TRANSFER_TYPE_NONE,
            (_, true) => TRANSFER_TYPE_IN,
            (_, false) => TRANSFER_TYPE_OUT,
        };
        let held = device.endpoint_0.push_held(setup, SETUP_PACKET_BYTES, SETUP_STAGE << TYPE_SHIFT | IMMEDIATE_DATA | transfer_type);
        if length > 0 {
            let direction = if device_to_host { DIRECTION_IN } else { 0 };
            device.endpoint_0.push(device.buffer.device, length as u32, DATA_STAGE << TYPE_SHIFT | direction);
        }
        let status_direction = if length > 0 && device_to_host { 0 } else { DIRECTION_IN };
        device.endpoint_0.push(0, 0, STATUS_STAGE << TYPE_SHIFT | INTERRUPT_ON_COMPLETION | status_direction);
        Ring::release(held);
        self.ring_doorbell(usize::from(device.slot), ENDPOINT_0_TARGET);

        let slot = device.slot;
        let event = self.wait_for(|event| event.kind == TRANSFER_EVENT && event.slot == slot);
        let code = event.map(|event| event.completion_code());
        if code != Some(SUCCESS) && code != Some(SHORT_PACKET) {
            return Err(DeviceError::Transfer { code });
        }
        Ok(())
    }

    /// A control transfer that reads into `into`, which the device may not fill.
    pub fn control_in(&mut self, device: &mut Device, request: Request, into: &mut [u8]) -> Result<(), DeviceError> {
        self.control(device, request, into.len())?;
        for (index, byte) in into.iter_mut().enumerate() {
            let word = read_word(device.buffer.cpu + index / WORD * WORD);
            *byte = (word >> (index % WORD * BITS_PER_BYTE)) as u8;
        }
        Ok(())
    }

    /// A control transfer with no data, such as SET_CONFIGURATION or SET_FEATURE.
    pub fn control_out(&mut self, device: &mut Device, request: Request) -> Result<(), DeviceError> {
        self.control(device, request, 0)
    }

    /// Selects a device's first configuration, which it needs before its interfaces do
    /// anything. Returns the configuration's value.
    pub fn select_configuration(&mut self, device: &mut Device) -> Result<u8, DeviceError> {
        let mut header = [0u8; CONFIGURATION_HEADER_BYTES];
        self.get_descriptor(device, CONFIGURATION_DESCRIPTOR, &mut header)?;
        let value = header[CONFIGURATION_VALUE_AT];
        let request = Request { request_type: STANDARD_DEVICE_OUT, request: SET_CONFIGURATION, value: u16::from(value), index: 0 };
        self.control_out(device, request)?;
        Ok(value)
    }

    /// Reads a standard descriptor of `kind`, index 0. Returns how many bytes it says it
    /// has, at most `into`'s length.
    pub fn get_descriptor(&mut self, device: &mut Device, kind: u8, into: &mut [u8]) -> Result<usize, DeviceError> {
        let request = Request { request_type: STANDARD_DEVICE_IN, request: GET_DESCRIPTOR, value: u16::from(kind) << DESCRIPTOR_TYPE_SHIFT, index: 0 };
        self.control_in(device, request, into)?;
        Ok(usize::from(into[0]).min(into.len()))
    }
}
