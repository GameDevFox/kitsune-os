//! HID keyboards and mice with boot interfaces: each interface's interrupt endpoint is
//! started, and `poll` hands on what arrives, as the keys typed and the mouse's movement,
//! for the kernel to put where it belongs. Game controllers that speak GIP are listened to
//! the same way, with what's particular to them in `gip.rs`.
//!
//! Keyboards are switched to the boot protocol, HID 1.11 appendix B, whose reports have a
//! fixed layout. Mice stay in report protocol and are read by what their report descriptor
//! says, through the `hid_report` crate, as Linux does: the `1997:2433` dongle accepts
//! SET_PROTOCOL(boot) but goes on sending numbered reports.

use super::describe::Place;
use super::endpoints::{Endpoint, Interrupt};
use super::gip::Controller;
use super::rings::{Running, SUCCESS};
use super::slots::{Device, DeviceError, Request, SHORT_PACKET, TRANSFER_EVENT};
use hid_report::keyboard::{self, Key, REPORT_BYTES};
use hid_report::MouseLayout;

/// Enough for a dongle's keyboard, mouse and anything else it has.
pub const MOST_ENDPOINTS_PER_DEVICE: usize = 4;
const MOST_LISTENERS: usize = 8;

/// Class requests to an interface, section 7.2: SET_IDLE with 0 asks a keyboard to report
/// only when something changes, and SET_PROTOCOL selects the boot or report protocol.
const CLASS_INTERFACE_OUT: u8 = 0x21;
const SET_IDLE: u8 = 0x0A;
const SET_PROTOCOL: u8 = 0x0B;
const BOOT_PROTOCOL: u16 = 0;
const REPORT_PROTOCOL: u16 = 1;
const REPORT_ONLY_CHANGES: u16 = 0;
/// An interface's report descriptor, section 7.1.1: a standard request to the interface
/// for descriptor type 0x22. These dongles' are 116 and 148 bytes.
const STANDARD_INTERFACE_IN: u8 = 0x81;
const GET_DESCRIPTOR: u8 = 0x06;
const REPORT_DESCRIPTOR: u16 = 0x22 << 8;
const REPORT_DESCRIPTOR_BYTES: usize = 512;
/// SET_INTERFACE, USB 2.0 section 9.4.10: a standard request selecting an interface's
/// alternate setting. A wired Xbox controller's audio is interface 1, and `xpad` selects its
/// setting 0, with no endpoints, before waking it, as some send no input until then: this
/// one, 045e:0b12 on firmware 5.09, sent nothing on a real boot without it.
const STANDARD_INTERFACE_OUT: u8 = 0x01;
const SET_INTERFACE: u8 = 0x0B;
const GIP_AUDIO_INTERFACE: u16 = 1;
const NO_AUDIO_SETTING: u16 = 0;

/// The most of any report that's read: a mouse's in report protocol can be longer than a
/// keyboard's.
const MOST_REPORT_BYTES: usize = 64;

/// What a keyboard, mouse or game controller did.
#[derive(Clone, Copy)]
pub enum Input {
    /// A key was pressed.
    Key(Key),
    /// A key was let go.
    KeyUp(Key),
    /// The mouse moved this far, in its own units.
    Move { x: i32, y: i32 },
    /// What a game controller's button or right stick, newly pressed or leaned, stands for.
    Action(actions::Action),
    /// How a game controller is, after each packet.
    Pad(actions::pad::Reported),
    /// Something was unplugged or switched off, perhaps a controller holding a button.
    Unplugged,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Keyboard,
    Mouse,
    /// A game controller speaking GIP, which also needs its OUT endpoint.
    Gip,
}

/// An interface to listen to, found in a configuration descriptor.
#[derive(Clone, Copy)]
pub struct Interface {
    pub interface: u8,
    pub kind: Kind,
    pub endpoint: Interrupt,
    /// The interrupt OUT endpoint, for a kind that sends.
    pub out: Option<Interrupt>,
}

impl Interface {
    pub const NONE: Interface = Interface { interface: 0, kind: Kind::Keyboard, endpoint: Interrupt::NONE, out: None };
}

struct Listener {
    place: Place,
    kind: Kind,
    endpoint: Endpoint,
    out: Option<Endpoint>,
    controller: Option<Controller>,
    /// Where a mouse's fields are in its reports.
    layout: MouseLayout,
    /// A keyboard's last report, to tell a key just pressed from one held.
    previous: [u8; REPORT_BYTES],
    /// Whether its endpoint has stopped, after a failed report.
    stopped: bool,
}

/// Every endpoint being listened to, across devices.
pub struct Listeners {
    list: [Option<Listener>; MOST_LISTENERS],
}

impl Listeners {
    pub const fn new() -> Self {
        Self { list: [const { None }; MOST_LISTENERS] }
    }
}

fn set_protocol(running: &mut Running, device: &mut Device, interface: u16, protocol: u16) -> Result<(), DeviceError> {
    running.control_out(device, Request { request_type: CLASS_INTERFACE_OUT, request: SET_PROTOCOL, value: protocol, index: interface })
}

/// Switches a keyboard to its boot protocol, and asks it to report only changes.
fn start_keyboard(running: &mut Running, device: &mut Device, place: Place, interface: u16) -> Result<(), DeviceError> {
    set_protocol(running, device, interface, BOOT_PROTOCOL)?;
    // Some keyboards refuse SET_IDLE, and only report changes anyway.
    let idle = Request { request_type: CLASS_INTERFACE_OUT, request: SET_IDLE, value: REPORT_ONLY_CHANGES, index: interface };
    if running.control_out(device, idle).is_err() {
        println!("USB: {place}: SET_IDLE refused on interface {interface}, which is allowed.");
    }
    Ok(())
}

/// Finds a mouse's layout in its report descriptor, and keeps it in report protocol. If
/// the descriptor can't be read or has no relative mouse in it, falls back to boot.
fn start_mouse(running: &mut Running, device: &mut Device, place: Place, interface: u16) -> Result<MouseLayout, DeviceError> {
    let mut descriptor = [0u8; REPORT_DESCRIPTOR_BYTES];
    let request = Request { request_type: STANDARD_INTERFACE_IN, request: GET_DESCRIPTOR, value: REPORT_DESCRIPTOR, index: interface };
    let layout = match running.control_in(device, request, &mut descriptor) {
        Ok(()) => hid_report::mouse_layout(&descriptor),
        Err(_) => None,
    };
    let Some(layout) = layout else {
        println!("USB: {place}: interface {interface}'s report descriptor has no mouse that can be read, so it's switched to boot protocol.");
        set_protocol(running, device, interface, BOOT_PROTOCOL)?;
        return Ok(MouseLayout::BOOT);
    };
    set_protocol(running, device, interface, REPORT_PROTOCOL)?;
    let id = layout.report_id.map_or(0, u32::from);
    println!(
        "USB: {place}: interface {interface}'s mouse is report {id}, {} button(s) at bit {}, X and Y {}-bit at bits {} and {}.",
        layout.buttons.bits, layout.buttons.bit, layout.x.bits, layout.x.bit, layout.y.bit
    );
    Ok(layout)
}

/// Starts each interface, keyboards in boot protocol, mice as their descriptors say, and
/// game controllers by waking them, starts its endpoints, and adds it to `listeners`.
/// Returns how many were started.
pub fn start(running: &mut Running, device: &mut Device, place: Place, interfaces: &[Interface], listeners: &mut Listeners) -> Result<usize, DeviceError> {
    let mut layouts = [MouseLayout::BOOT; MOST_ENDPOINTS_PER_DEVICE];
    for (found, layout) in interfaces.iter().zip(layouts.iter_mut()) {
        let index = u16::from(found.interface);
        match found.kind {
            Kind::Keyboard => start_keyboard(running, device, place, index)?,
            Kind::Mouse => *layout = start_mouse(running, device, place, index)?,
            Kind::Gip => {
                let request = Request { request_type: STANDARD_INTERFACE_OUT, request: SET_INTERFACE, value: NO_AUDIO_SETTING, index: GIP_AUDIO_INTERFACE };
                if running.control_out(device, request).is_err() {
                    println!("USB: {place}: the controller refused to turn its audio off, which it may not have.");
                }
            }
        }
    }
    // Every endpoint goes in one Configure Endpoint: each interface's IN, then any OUT.
    let mut endpoints = [Interrupt::NONE; MOST_ENDPOINTS_PER_DEVICE];
    let mut count = 0;
    for endpoint in interfaces.iter().flat_map(|found| [Some(found.endpoint), found.out]).flatten() {
        if count == MOST_ENDPOINTS_PER_DEVICE {
            break;
        }
        endpoints[count] = endpoint;
        count += 1;
    }
    let mut started = [const { None }; MOST_ENDPOINTS_PER_DEVICE];
    running.configure_interrupt(device, &endpoints[..count], &mut started[..count])?;
    let mut take = |wanted: Interrupt| {
        let at = endpoints[..count].iter().position(|endpoint| endpoint.index() == wanted.index())?;
        started[at].take()
    };
    let mut added = 0;
    for (found, layout) in interfaces.iter().zip(layouts) {
        let Some(mut endpoint) = take(found.endpoint) else { continue };
        let mut out = found.out.and_then(&mut take);
        let Some(free) = listeners.list.iter_mut().find(|entry| entry.is_none()) else { break };
        running.queue_in(&mut endpoint);
        let controller = match (found.kind, out.as_mut()) {
            (Kind::Gip, Some(out)) => Some(Controller::start(running, out)),
            _ => None,
        };
        *free = Some(Listener { place, kind: found.kind, endpoint, out, controller, layout, previous: [0; REPORT_BYTES], stopped: false });
        added += 1;
    }
    Ok(added)
}

impl Listeners {
    /// How many endpoints are being listened to.
    pub fn count(&self) -> usize {
        self.list.iter().flatten().filter(|listener| !listener.stopped).count()
    }
}

/// Hands each key just let go, then each just pressed, in a keyboard's report to `input`.
fn keyboard_report(listener: &mut Listener, report: &[u8; REPORT_BYTES], input: &mut impl FnMut(Input)) {
    let modifiers = keyboard::modifiers(report);
    for usage in keyboard::released(&listener.previous, report) {
        if let Some(key) = keyboard::key(usage, keyboard::modifiers(&listener.previous)) {
            input(Input::KeyUp(key));
        }
    }
    for usage in keyboard::pressed(&listener.previous, report) {
        if let Some(key) = keyboard::key(usage, modifiers) {
            input(Input::Key(key));
        }
    }
    listener.previous = *report;
}

/// Hands a mouse report's movement to `input`, if it's the mouse's report rather than
/// another on the same endpoint, such as media keys. Buttons are left for later.
fn mouse_report(listener: &Listener, report: &[u8], input: &mut impl FnMut(Input)) {
    let Some(movement) = listener.layout.decode(report) else { return };
    if movement.x != 0 || movement.y != 0 {
        input(Input::Move { x: movement.x, y: movement.y });
    }
}

/// Stops listening to every endpoint of the device in `slot`, which has gone, returning
/// how many there were.
pub fn forget(listeners: &mut Listeners, slot: u8) -> usize {
    let mut forgotten = 0;
    for entry in listeners.list.iter_mut() {
        if entry.as_ref().is_some_and(|listener| listener.endpoint.slot == slot) {
            *entry = None;
            forgotten += 1;
        }
    }
    forgotten
}

/// Handles every report that has arrived, without waiting for more, handing what each
/// says to `input` and asking its endpoint for the next.
pub fn poll(running: &mut Running, listeners: &mut Listeners, input: &mut impl FnMut(Input)) {
    while let Some(event) = running.next_event() {
        if event.kind != TRANSFER_EVENT {
            continue;
        }
        let code = event.completion_code();
        let is_out = |endpoint: &Option<Endpoint>| endpoint.as_ref().is_some_and(|out| out.slot == event.slot && out.index == event.endpoint);
        // A packet sent: nothing to do unless it failed.
        if let Some(listener) = listeners.list.iter().flatten().find(|l| is_out(&l.out)) {
            if code != SUCCESS {
                println!("USB: {}: a packet sent failed with completion code {code}.", listener.place);
            }
            continue;
        }
        let found = listeners.list.iter_mut().flatten().find(|l| l.endpoint.slot == event.slot && l.endpoint.index == event.endpoint);
        let Some(listener) = found else {
            println!("USB: a transfer on slot {}, endpoint {}, that nothing is listening for.", event.slot, event.endpoint);
            continue;
        };
        if code != SUCCESS && code != SHORT_PACKET {
            println!("USB: {}: a report failed with completion code {code}, so that endpoint stops.", listener.place);
            listener.stopped = true;
            continue;
        }
        let mut report = [0u8; MOST_REPORT_BYTES];
        let received = listener.endpoint.received(event.status).min(MOST_REPORT_BYTES);
        listener.endpoint.read(&mut report[..received]);
        match listener.kind {
            Kind::Keyboard => {
                let mut keys = [0u8; REPORT_BYTES];
                keys.copy_from_slice(&report[..REPORT_BYTES]);
                keyboard_report(listener, &keys, input);
            }
            Kind::Mouse => mouse_report(listener, &report[..received], input),
            Kind::Gip => {
                if let (Some(controller), Some(out)) = (listener.controller.as_mut(), listener.out.as_mut()) {
                    controller.packet(running, out, listener.place, &report[..received], input);
                }
            }
        }
        running.queue_in(&mut listener.endpoint);
    }
}
