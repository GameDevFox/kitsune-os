//! Finding out what a device is and printing it: its address, device descriptor, and
//! either, for a hub, what's on its ports, or its configuration's interfaces and
//! endpoints. Descriptor layouts are USB 2.0 chapter 9's.

use core::fmt;

use super::endpoints::{Direction, Interrupt};
use super::hid::{self, Interface, Kind, Listeners, MOST_ENDPOINTS_PER_DEVICE};
use super::rings::Running;
use super::slots::{Attachment, Device, DeviceError};
use super::hub_ports::{describe_hub, Watched};

/// A standard device descriptor, section 9.6.1: 18 bytes, type 1. Its first 8 bytes,
/// ending with endpoint 0's packet size, can be read with any packet size.
const DEVICE_DESCRIPTOR: u8 = 1;
const DEVICE_DESCRIPTOR_BYTES: usize = 18;
const DEVICE_DESCRIPTOR_START: usize = 8;
const USB_VERSION_AT: usize = 2;
const CLASS_AT: usize = 4;
const SUBCLASS_AT: usize = 5;
const PROTOCOL_AT: usize = 6;
const MAX_PACKET_AT: usize = 7;
const VENDOR_AT: usize = 8;
const PRODUCT_AT: usize = 10;
const RELEASE_AT: usize = 12;
const CONFIGURATIONS_AT: usize = 17;
const BCD_MAJOR_SHIFT: u16 = 8;
const BCD_MINOR_MASK: u16 = 0xFF;
const HUB_CLASS: u8 = 9;
/// A hub's device protocol: 2 means a translator per port.
const MULTIPLE_TRANSLATORS_PROTOCOL: u8 = 2;

/// A configuration descriptor and everything after it, section 9.6.3: its total length
/// at byte 2, then interface, class and endpoint descriptors, each starting with its
/// length and type.
const CONFIGURATION_DESCRIPTOR: u8 = 2;
const CONFIGURATION_BYTES: usize = 256;
const TOTAL_LENGTH_AT: usize = 2;
const DESCRIPTOR_TYPE_AT: usize = 1;
const INTERFACES_AT: usize = 4;
const CONFIGURATION_VALUE_AT: usize = 5;
const INTERFACE_DESCRIPTOR: u8 = 4;
const INTERFACE_NUMBER_AT: usize = 2;
const ALTERNATE_SETTING_AT: usize = 3;
const ENDPOINTS_AT: usize = 4;
const INTERFACE_CLASS_AT: usize = 5;
const INTERFACE_SUBCLASS_AT: usize = 6;
const INTERFACE_PROTOCOL_AT: usize = 7;
const ENDPOINT_DESCRIPTOR: u8 = 5;
const ENDPOINT_ADDRESS_AT: usize = 2;
const ENDPOINT_ATTRIBUTES_AT: usize = 3;
const ENDPOINT_PACKET_AT: usize = 4;
const ENDPOINT_INTERVAL_AT: usize = 6;
const ENDPOINT_IN: u8 = 0x80;
const ENDPOINT_NUMBER_MASK: u8 = 0x0F;
const TRANSFER_TYPE_MASK: u8 = 0x3;
const INTERRUPT_TRANSFER: u8 = 0x3;
/// HID's own descriptor, inside an interface, gives its report descriptor's length.
const HID_DESCRIPTOR: u8 = 0x21;
const REPORT_LENGTH_AT: usize = 7;
const HID_CLASS: u8 = 3;
/// HID's boot interface subclass, and its two boot protocols (HID 1.11, appendix B).
const BOOT_SUBCLASS: u8 = 1;
const KEYBOARD_PROTOCOL: u8 = 1;
const MOUSE_PROTOCOL: u8 = 2;
/// GIP, Xbox One and Series controllers' protocol, in a vendor-specific class. Their
/// buttons are on interface 0, as Linux's `xpad` has it; the rest carry audio and more.
const VENDOR_CLASS: u8 = 255;
const GIP_SUBCLASS: u8 = 71;
const GIP_PROTOCOL: u8 = 208;
const GIP_DATA_INTERFACE: u8 = 0;

/// Where a device is, for printing: a root port, or a port of the hub on one.
#[derive(Clone, Copy)]
pub struct Place {
    pub(super) port: u8,
    pub(super) hub_port: Option<u8>,
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self.hub_port {
            None => write!(formatter, "port {}", self.port),
            Some(hub_port) => write!(formatter, "hub port {hub_port}"),
        }
    }
}

fn little_endian_u16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

pub(super) fn print_failure(place: Place, what: &str, error: &DeviceError) {
    match error {
        DeviceError::Command { name, code: None } => println!("USB: {place}: {what}: {name} got no answer."),
        DeviceError::Command { name, code: Some(code) } => println!("USB: {place}: {what}: {name} failed, completion code {code}."),
        DeviceError::Transfer { code: None } => println!("USB: {place}: {what}: a transfer got no answer."),
        DeviceError::Transfer { code: Some(code) } => println!("USB: {place}: {what}: a transfer failed, completion code {code}."),
        DeviceError::OutOfMemory => println!("USB: {place}: {what}: out of memory."),
        DeviceError::UnsupportedSpeed { speed } => println!("USB: {place}: {what}: port speed {speed} isn't set up yet."),
    }
}

/// What the device descriptor says matters later: its class and protocol.
struct Identity {
    class: u8,
    protocol: u8,
}

/// Reads the device descriptor: its first 8 bytes, then, with endpoint 0's packet size
/// set from them if it differs, all of it. Prints it.
fn identify(running: &mut Running, device: &mut Device, place: Place) -> Option<Identity> {
    let mut start = [0u8; DEVICE_DESCRIPTOR_START];
    if let Err(error) = running.get_descriptor(device, DEVICE_DESCRIPTOR, &mut start) {
        print_failure(place, "no device descriptor", &error);
        return None;
    }
    let packet = u32::from(start[MAX_PACKET_AT]);
    if packet != device.control_packet {
        if let Err(error) = running.set_control_packet(device, packet) {
            print_failure(place, "endpoint 0's packet size not set", &error);
            return None;
        }
    }
    let mut descriptor = [0u8; DEVICE_DESCRIPTOR_BYTES];
    match running.get_descriptor(device, DEVICE_DESCRIPTOR, &mut descriptor) {
        Ok(DEVICE_DESCRIPTOR_BYTES) => {}
        Ok(length) => {
            println!("USB: {place}: the device descriptor was {length} bytes, not {DEVICE_DESCRIPTOR_BYTES}.");
            return None;
        }
        Err(error) => {
            print_failure(place, "no device descriptor", &error);
            return None;
        }
    }
    let usb = little_endian_u16(&descriptor, USB_VERSION_AT);
    let release = little_endian_u16(&descriptor, RELEASE_AT);
    let class = descriptor[CLASS_AT];
    let kind = if class == HUB_CLASS { ", a hub" } else { "" };
    println!(
        "USB: {place}: {:04x}:{:04x}, USB {:x}.{:02x}, class {class}{kind}, subclass {}, protocol {}, release {:x}.{:02x}, endpoint 0 packets of {}, {} configuration(s).",
        little_endian_u16(&descriptor, VENDOR_AT),
        little_endian_u16(&descriptor, PRODUCT_AT),
        usb >> BCD_MAJOR_SHIFT,
        usb & BCD_MINOR_MASK,
        descriptor[SUBCLASS_AT],
        descriptor[PROTOCOL_AT],
        release >> BCD_MAJOR_SHIFT,
        release & BCD_MINOR_MASK,
        descriptor[MAX_PACKET_AT],
        descriptor[CONFIGURATIONS_AT],
    );
    Some(Identity { class, protocol: descriptor[PROTOCOL_AT] })
}

fn interface_kind(class: u8, subclass: u8, protocol: u8) -> &'static str {
    match (class, subclass, protocol) {
        (HID_CLASS, BOOT_SUBCLASS, KEYBOARD_PROTOCOL) => "HID, boot keyboard",
        (HID_CLASS, BOOT_SUBCLASS, MOUSE_PROTOCOL) => "HID, boot mouse",
        (HID_CLASS, _, _) => "HID, no boot protocol",
        (VENDOR_CLASS, GIP_SUBCLASS, GIP_PROTOCOL) => "GIP, a game controller's",
        _ => "not HID",
    }
}

fn transfer_type(attributes: u8) -> &'static str {
    match attributes & TRANSFER_TYPE_MASK {
        0 => "control",
        1 => "isochronous",
        2 => "bulk",
        _ => "interrupt",
    }
}

/// An interface being read, waiting for the endpoints its kind needs.
#[derive(Clone, Copy)]
struct Waiting {
    interface: u8,
    kind: Kind,
    endpoint: Option<Interrupt>,
    out: Option<Interrupt>,
}

/// The interfaces found so far to listen to, each with its first interrupt IN endpoint,
/// and a game controller's OUT one too.
struct Found {
    list: [Option<Interface>; MOST_ENDPOINTS_PER_DEVICE],
    /// One whose endpoints haven't all come yet. The next interface drops it.
    waiting: Option<Waiting>,
}

impl Found {
    /// Only an interface's first alternate setting is the one in use, as nothing selects
    /// another.
    fn interface(&mut self, number: u8, alternate: u8, class: u8, subclass: u8, protocol: u8) {
        let kind = match (class, subclass, protocol) {
            _ if alternate != 0 => None,
            (HID_CLASS, BOOT_SUBCLASS, KEYBOARD_PROTOCOL) => Some(Kind::Keyboard),
            (HID_CLASS, BOOT_SUBCLASS, MOUSE_PROTOCOL) => Some(Kind::Mouse),
            (VENDOR_CLASS, GIP_SUBCLASS, GIP_PROTOCOL) if number == GIP_DATA_INTERFACE => Some(Kind::Gip),
            _ => None,
        };
        self.waiting = kind.map(|kind| Waiting { interface: number, kind, endpoint: None, out: None });
    }

    fn endpoint(&mut self, address: u8, attributes: u8, max_packet: u16, interval: u8) {
        let Some(waiting) = self.waiting.as_mut() else { return };
        if attributes & TRANSFER_TYPE_MASK != INTERRUPT_TRANSFER {
            return;
        }
        let direction = if address & ENDPOINT_IN != 0 { Direction::In } else { Direction::Out };
        let endpoint = Interrupt { number: address & ENDPOINT_NUMBER_MASK, direction, max_packet, interval };
        match direction {
            Direction::In => waiting.endpoint = waiting.endpoint.or(Some(endpoint)),
            Direction::Out => waiting.out = waiting.out.or(Some(endpoint)),
        }
        let out_needed = waiting.kind == Kind::Gip;
        let Some(endpoint) = waiting.endpoint else { return };
        if out_needed && waiting.out.is_none() {
            return;
        }
        let interface = Interface { interface: waiting.interface, kind: waiting.kind, endpoint, out: waiting.out.filter(|_| out_needed) };
        if let Some(free) = self.list.iter_mut().find(|entry| entry.is_none()) {
            *free = Some(interface);
        }
        self.waiting = None;
    }
}

/// Reads the configuration descriptor with everything after it, prints each interface
/// and endpoint, and returns the boot keyboards and mice. Reads only: nothing is selected.
fn describe_configuration(running: &mut Running, device: &mut Device, place: Place) -> Found {
    let mut found = Found { list: [None; MOST_ENDPOINTS_PER_DEVICE], waiting: None };
    let mut bytes = [0u8; CONFIGURATION_BYTES];
    if let Err(error) = running.get_descriptor(device, CONFIGURATION_DESCRIPTOR, &mut bytes[..CONFIGURATION_VALUE_AT + 1]) {
        print_failure(place, "no configuration descriptor", &error);
        return found;
    }
    let total = usize::from(little_endian_u16(&bytes, TOTAL_LENGTH_AT));
    let length = total.min(CONFIGURATION_BYTES);
    if let Err(error) = running.get_descriptor(device, CONFIGURATION_DESCRIPTOR, &mut bytes[..length]) {
        print_failure(place, "no configuration descriptor", &error);
        return found;
    }
    let cut = if total > length { ", cut short" } else { "" };
    println!("USB: {place}: configuration {}, {} interface(s), {total} bytes{cut}.", bytes[CONFIGURATION_VALUE_AT], bytes[INTERFACES_AT]);
    let mut at = 0;
    while at + DESCRIPTOR_TYPE_AT < length && bytes[at] != 0 {
        let descriptor = &bytes[at..(at + usize::from(bytes[at])).min(length)];
        match descriptor.get(DESCRIPTOR_TYPE_AT) {
            Some(&INTERFACE_DESCRIPTOR) if descriptor.len() > INTERFACE_PROTOCOL_AT => {
                let (number, class) = (descriptor[INTERFACE_NUMBER_AT], descriptor[INTERFACE_CLASS_AT]);
                let (subclass, protocol) = (descriptor[INTERFACE_SUBCLASS_AT], descriptor[INTERFACE_PROTOCOL_AT]);
                println!(
                    "USB: {place}:   interface {number}: class {class}, subclass {subclass}, protocol {protocol}, {}, {} endpoint(s).",
                    interface_kind(class, subclass, protocol),
                    descriptor[ENDPOINTS_AT],
                );
                found.interface(number, descriptor[ALTERNATE_SETTING_AT], class, subclass, protocol);
            }
            Some(&HID_DESCRIPTOR) if descriptor.len() > REPORT_LENGTH_AT + 1 => {
                println!("USB: {place}:     its report descriptor is {} bytes.", little_endian_u16(descriptor, REPORT_LENGTH_AT));
            }
            Some(&ENDPOINT_DESCRIPTOR) if descriptor.len() > ENDPOINT_INTERVAL_AT => {
                let address = descriptor[ENDPOINT_ADDRESS_AT];
                let direction = if address & ENDPOINT_IN != 0 { "IN" } else { "OUT" };
                println!(
                    "USB: {place}:     endpoint {} {direction}, {}, packets of {}, interval {}.",
                    address & ENDPOINT_NUMBER_MASK,
                    transfer_type(descriptor[ENDPOINT_ATTRIBUTES_AT]),
                    little_endian_u16(descriptor, ENDPOINT_PACKET_AT),
                    descriptor[ENDPOINT_INTERVAL_AT],
                );
                found.endpoint(address, descriptor[ENDPOINT_ATTRIBUTES_AT], little_endian_u16(descriptor, ENDPOINT_PACKET_AT), descriptor[ENDPOINT_INTERVAL_AT]);
            }
            _ => {}
        }
        at += usize::from(bytes[at]);
    }
    found
}

/// Addresses the device at `attachment` and describes it. A hub's ports are described in
/// turn; anything else with boot keyboards, mice or a GIP game controller is configured,
/// and they're started and added to `listeners`. Returns the slot it was given, if any.
pub(super) fn describe(running: &mut Running, attachment: &Attachment, place: Place, listeners: &mut Listeners, watched: &mut Option<Watched>) -> Option<u8> {
    let mut device = match running.address_device(attachment) {
        Ok(device) => device,
        Err(error) => {
            print_failure(place, "not addressed", &error);
            return None;
        }
    };
    println!("USB: {place}: slot {}, USB address {}, slot state {}.", device.slot, device.address, device.state);
    let slot = Some(device.slot);
    let Some(identity) = identify(running, &mut device, place) else {
        return slot;
    };
    if identity.class == HUB_CLASS {
        describe_hub(running, device, identity.protocol == MULTIPLE_TRANSLATORS_PROTOCOL, place, listeners, watched);
        return slot;
    }
    let found = describe_configuration(running, &mut device, place);
    let mut interfaces = [Interface::NONE; MOST_ENDPOINTS_PER_DEVICE];
    let mut count = 0;
    for interface in found.list.iter().flatten() {
        interfaces[count] = *interface;
        count += 1;
    }
    if count == 0 {
        return slot;
    }
    if let Err(error) = running.select_configuration(&mut device) {
        print_failure(place, "not configured", &error);
        return slot;
    }
    match hid::start(running, &mut device, place, &interfaces[..count], listeners) {
        Ok(started) => println!("USB: {place}: {started} interface(s) started."),
        Err(error) => print_failure(place, "interfaces not started", &error),
    }
    slot
}

/// Describes the device on root port `port`, running at `speed` as its port reports, and
/// keeps the first hub found in `watched`.
pub fn describe_root_port(running: &mut Running, port: u8, speed: u32, listeners: &mut Listeners, watched: &mut Option<Watched>) {
    let attachment = Attachment { root_port: port, speed, route: 0, translator: None };
    describe(running, &attachment, Place { port, hub_port: None }, listeners, watched);
}
