//! The xHCI check, which `pcie::check` hands a controller to, and everything it prints.

use super::rings::{Event, StartError, COMMAND_COMPLETION, PORT_STATUS_CHANGE, SUCCESS};
use super::describe;
use super::hid::Listeners;
use super::slots::TRANSFER_EVENT;
use super::*;

const MICROSECONDS_PER_MILLISECOND: u32 = 1000;
/// How long to wait for a command's completion.
const COMMAND_WAIT_MICROSECONDS: u32 = 100_000;
/// A port status change event names its port in the top byte of its parameter.
const EVENT_PORT_SHIFT: u32 = 24;
const EVENT_PORT_MASK: u64 = 0xFF;
const ADDRESSES_64_BIT: u32 = 1 << 0;
const ENABLED: u32 = 1 << 1;
const POWERED: u32 = 1 << 9;
/// Set for a device that can't be unplugged, such as a hub built into the board.
const NOT_REMOVABLE: u32 = 1 << 30;
const VERSION_MAJOR_SHIFT: u32 = 8;
/// Versions the spec has had, 0.96 to 1.2, and the smallest the capability registers can
/// be, whose length is a whole number of words. Anything else means the reads aren't
/// reaching a controller: without the root complex's window they gave `0xdead` patterns.
const OLDEST_VERSION: u16 = 0x0096;
const NEWEST_VERSION: u16 = 0x0120;
const SMALLEST_LENGTH: u8 = 0x20;
const WORD_BYTES: u8 = 4;
const VERSION_MINOR_MASK: u16 = 0xFF;

/// The spec's default speed IDs, section 7.2.2.1.1.
fn speed_name(id: u32) -> &'static str {
    match id {
        0 => "a speed not known until the port is reset",
        1 => "full speed",
        2 => "low speed",
        3 => "high speed",
        4 => "SuperSpeed",
        5 => "SuperSpeedPlus",
        _ => "unknown speed",
    }
}

/// Prints what the controller is, and whether its registers look like a controller's
/// at all. Reads only. Returns whether they did.
pub fn describe(xhci: &Xhci) -> bool {
    let capabilities = xhci.capabilities();
    let plausible = (OLDEST_VERSION..=NEWEST_VERSION).contains(&capabilities.version)
        && capabilities.length >= SMALLEST_LENGTH
        && capabilities.length.is_multiple_of(WORD_BYTES);
    if !plausible {
        println!("xHCI: the first register reads {:#010x}, not a controller's, so nothing more was read.", xhci.read(CAPABILITIES));
        return false;
    }
    let version = capabilities.version;
    println!(
        "xHCI: version {:x}.{:02x}, {} slots, {} interrupters, {} ports, operational registers at +{:#x}.",
        version >> VERSION_MAJOR_SHIFT,
        version & VERSION_MINOR_MASK,
        capabilities.slots,
        capabilities.interrupters,
        capabilities.ports,
        capabilities.length
    );
    true
}

/// Prints whether the controller is running, and which ports have something plugged in.
/// Reads only.
pub fn report_ports(xhci: &Xhci) {
    let status = xhci.operational(USB_STATUS);
    let halted = if status & HALTED != 0 { "halted" } else { "running" };
    let ready = if status & NOT_READY != 0 { "not ready" } else { "ready" };
    println!("xHCI: status {status:#010x}, {halted}, {ready}.");
    for number in 1..=xhci.capabilities().ports {
        let port = xhci.port(number);
        let power = if port & POWERED != 0 { "powered" } else { "unpowered" };
        if port & CONNECTED != 0 {
            let speed = speed_name((port >> SPEED_SHIFT) & SPEED_MASK);
            let enabled = if port & ENABLED != 0 { "enabled" } else { "not enabled" };
            let removable = if port & NOT_REMOVABLE != 0 { ", built in" } else { "" };
            println!("xHCI: port {number}: {port:#010x}, {power}, {enabled}, something connected{removable} at {speed}.");
        } else {
            println!("xHCI: port {number}: {port:#010x}, {power}, nothing connected.");
        }
    }
}

const FIRST: &str = "first";
const SECOND: &str = "second";

/// Sends a No Op command and waits for its completion, printing every event on the way.
/// Returns whether it completed.
fn no_op(running: &mut rings::Running, which: &str) -> bool {
    let start = board::microseconds();
    let sent = running.send_no_op();
    while board::microseconds().wrapping_sub(start) < COMMAND_WAIT_MICROSECONDS {
        if let Some(event) = running.next_event() {
            describe_event(&event);
            if event.kind == COMMAND_COMPLETION && event.parameter == sent {
                let result = if event.completion_code() == SUCCESS { "succeeded" } else { "FAILED" };
                println!("xHCI: the {which} No Op command {result}, {} us after it was sent.", board::microseconds().wrapping_sub(start));
                return true;
            }
        }
    }
    let error = if running.system_error() { ", and the controller reports a host system error" } else { "" };
    println!("xHCI: no completion for the {which} No Op command at {sent:#x}{error}.");
    false
}

fn describe_event(event: &Event) {
    match event.kind {
        PORT_STATUS_CHANGE => println!("xHCI: event: port {} changed.", (event.parameter >> EVENT_PORT_SHIFT) & EVENT_PORT_MASK),
        TRANSFER_EVENT => println!("xHCI: event: transfer on slot {}, code {}.", event.slot, event.completion_code()),
        COMMAND_COMPLETION => println!("xHCI: event: command at {:#x} completed, code {}.", event.parameter, event.completion_code()),
        kind => println!("xHCI: event: type {kind}, parameter {:#x}, status {:#010x}.", event.parameter, event.status),
    }
}

/// Resets the controller and the ports with something on them, starts it with `memory`,
/// sends a No Op command and waits for its completion, printing every event on the way,
/// then starts every keyboard and mouse it finds. If it found any, it's left running and
/// handed back; otherwise it's stopped and its ports are printed.
pub fn check(xhci: &Xhci, memory: DmaMemory) -> Option<Usb> {
    if !describe(xhci) {
        return None;
    }
    match xhci.reset() {
        Ok(took) => println!("xHCI: reset in {took} us."),
        Err(ResetError::NotThere) => println!("xHCI: not reset, as its registers read as all ones."),
        Err(ResetError::Running) => println!("xHCI: not reset, as it's running, and only a halted controller may be."),
        Err(ResetError::StuckResetting) => println!("xHCI: the reset bit didn't clear."),
        Err(ResetError::NeverReady) => println!("xHCI: reset, but never became ready."),
    }
    let (pages, page_bytes) = xhci.scratchpad();
    let addressing = if xhci.read(CAPABILITY_PARAMETERS_1) & ADDRESSES_64_BIT != 0 { "64-bit" } else { "32-bit" };
    println!("xHCI: {addressing} DMA addresses, and wants {pages} scratchpad pages of {page_bytes} bytes.");
    match xhci.start(memory) {
        Ok(mut running) => {
            println!("xHCI: running.");
            // Twice: the first may include the controller settling after it starts.
            for attempt in [FIRST, SECOND] {
                if !no_op(&mut running, attempt) {
                    break;
                }
            }
            let mut listeners = Listeners::new();
            let mut watched = None;
            // Ports are reset only now, with the controller running, as Linux does: a halted
            // controller sends no start-of-frame packets, so a device reset then suspends
            // after 3 ms of silence, and Address Device later failed with code 19 after
            // 608 ms of trying to reach it.
            for number in xhci.connected_ports() {
                match xhci.reset_port(number) {
                    Ok(took) => println!("xHCI: port {number} reset in {} ms.", took / MICROSECONDS_PER_MILLISECOND),
                    Err(PortResetError::NothingConnected) => {}
                    Err(PortResetError::NeverFinished { state }) => println!("xHCI: port {number}'s reset never finished: {state:#010x}."),
                }
                describe::describe_root_port(&mut running, number, (xhci.port(number) >> SPEED_SHIFT) & SPEED_MASK, &mut listeners, &mut watched);
            }
            let count = listeners.count();
            if count > 0 {
                println!("USB: {count} keyboard, mouse and controller endpoint(s) stay on: keys and buttons go to the screen, and the touchpads move the cursor.");
                return Some(Usb { running, listeners, watched, last_watch: crate::board::microseconds() });
            }
            if !running.stop() {
                println!("xHCI: it didn't halt when stopped.");
            }
        }
        Err(StartError::NotHalted) => println!("xHCI: not started, as it wasn't halted and ready."),
        Err(StartError::OutOfMemory { scratchpad_pages }) => println!("xHCI: not enough memory, with {scratchpad_pages} scratchpad pages."),
        Err(StartError::NeverRan { status }) => println!("xHCI: it never started running: status {status:#010x}."),
    }
    report_ports(xhci);
    None
}
