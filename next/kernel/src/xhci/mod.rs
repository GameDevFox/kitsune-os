//! An xHCI USB controller, as the xHCI specification lays it out: what it is, resetting
//! it and its ports here; starting it and sending commands in `rings`; devices in `slots`;
//! and the check that prints all of it in `report`.

mod describe;
mod endpoints;
mod gip;
mod hid;
mod hub;
mod memory;
mod report;
mod rings;
mod set_aside;
mod slots;
mod hub_ports;

use core::ptr::{read_volatile, write_volatile};

use crate::board;
pub use hid::Input;
pub use report::check;

/// A started controller and the keyboards and mice on it, kept running after the check.
pub struct Usb {
    running: rings::Running,
    listeners: hid::Listeners,
    watched: Option<hub_ports::Watched>,
    /// When `watched` was last looked at.
    last_watch: u32,
}

/// How often a hub's empty and unanswering ports are looked at: often enough that a
/// controller switched on starts within a second, rarely enough not to cost a frame.
const WATCH_MICROSECONDS: u32 = 1_000_000;

impl Usb {
    /// Handles every report that has arrived, handing what each says to `input`.
    pub fn poll(&mut self, input: &mut impl FnMut(Input)) {
        hid::poll(&mut self.running, &mut self.listeners, input);
        let now = board::microseconds();
        if now.wrapping_sub(self.last_watch) >= WATCH_MICROSECONDS {
            self.last_watch = now;
            if let Some(watched) = self.watched.as_mut() {
                watched.check(&mut self.running, &mut self.listeners, input);
            }
        }
    }

    /// Stops the controller, so its memory and the bridge can be used again. Returns
    /// whether it halted in time.
    pub fn stop(self) -> bool {
        self.running.stop()
    }
}
pub use memory::DmaMemory;


/// Capability registers, section 5.3: the length and version share the first word.
const CAPABILITIES: usize = 0x00;
const LENGTH_MASK: u32 = 0xFF;
const VERSION_SHIFT: u32 = 16;
/// HCSPARAMS1: slots in bits 7 to 0, interrupters in 18 to 8, ports in 31 to 24.
const STRUCTURAL_PARAMETERS_1: usize = 0x04;
const SLOTS_MASK: u32 = 0xFF;
const INTERRUPTERS_SHIFT: u32 = 8;
const INTERRUPTERS_MASK: u32 = 0x7FF;
const PORTS_SHIFT: u32 = 24;
/// HCCPARAMS1: bit 0 says it can use 64-bit addresses for DMA.
const CAPABILITY_PARAMETERS_1: usize = 0x10;

/// Operational registers, section 5.4, start `length` bytes in.
const USB_COMMAND: usize = 0x00;
const RUN: u32 = 1 << 0;
const HOST_CONTROLLER_RESET: u32 = 1 << 1;
/// Linux's `XHCI_RESET_SHORT_USEC`, for each of the reset's two waits.
const RESET_WAIT_MICROSECONDS: u32 = 250_000;
/// What a read gives when nothing answers.
const NOTHING_THERE: u32 = 0xFFFF_FFFF;
const USB_STATUS: usize = 0x04;
const HALTED: u32 = 1 << 0;
const NOT_READY: u32 = 1 << 11;
/// Each port's status and control, from 1, 16 bytes apart.
const FIRST_PORT: usize = 0x400;
const PORT_BYTES: usize = 0x10;
const CONNECTED: u32 = 1 << 0;
/// A port's bits by how writing them behaves, from Linux's `xhci-hub.c`. Read-only ones,
/// and read-write ones that must be written back as they were, or the port loses power:
/// together, a write that changes nothing. The rest clear when written with a 1,
/// including port enable, so writing back what was read would disable the port.
const PORT_READ_ONLY: u32 = (1 << 0) | (1 << 3) | (0xF << 10) | (1 << 30);
const PORT_PRESERVED: u32 = (0xF << 5) | (1 << 9) | (0x3 << 14) | (0x7 << 25);
/// Write 1 to start a reset; the port sets the change bit when it's done.
const PORT_RESET: u32 = 1 << 4;
const PORT_RESET_CHANGE: u32 = 1 << 21;
/// Far longer than a USB 2 reset's 50 ms.
const PORT_RESET_WAIT_MICROSECONDS: u32 = 500_000;
const SPEED_SHIFT: u32 = 10;
const SPEED_MASK: u32 = 0xF;

pub struct Capabilities {
    /// Where the operational registers start, in bytes.
    pub length: u8,
    /// BCD, such as 0x0100 for 1.0.
    pub version: u16,
    pub slots: u8,
    pub interrupters: u16,
    pub ports: u8,
}

/// A handle on the registers: only their address, so a copy is the same controller.
#[derive(Clone, Copy)]
pub struct Xhci {
    base: usize,
}

impl Xhci {
    /// `base` must be the controller's registers, in device memory.
    pub const fn new(base: usize) -> Self {
        Self { base }
    }

    fn read(&self, offset: usize) -> u32 {
        // SAFETY: the caller of `new` vouched for these registers.
        unsafe { read_volatile((self.base + offset) as *const u32) }
    }

    fn write_operational(&self, offset: usize, value: u32) {
        let register = self.base + usize::from(self.capabilities().length) + offset;
        // SAFETY: as in `read`.
        unsafe { write_volatile(register as *mut u32, value) };
    }

    pub fn capabilities(&self) -> Capabilities {
        let first = self.read(CAPABILITIES);
        let structural = self.read(STRUCTURAL_PARAMETERS_1);
        Capabilities {
            length: (first & LENGTH_MASK) as u8,
            version: (first >> VERSION_SHIFT) as u16,
            slots: (structural & SLOTS_MASK) as u8,
            interrupters: ((structural >> INTERRUPTERS_SHIFT) & INTERRUPTERS_MASK) as u16,
            ports: (structural >> PORTS_SHIFT) as u8,
        }
    }

    fn operational(&self, offset: usize) -> u32 {
        self.read(usize::from(self.capabilities().length) + offset)
    }

    /// A port's status and control register, numbered from 1, as the spec does.
    fn port_offset(number: u8) -> usize {
        FIRST_PORT + (usize::from(number) - 1) * PORT_BYTES
    }

    fn port(&self, number: u8) -> u32 {
        self.operational(Self::port_offset(number))
    }

    /// Resets a port, which is what enables a USB 2 one and settles its speed, and clears
    /// the change bit the reset sets. Returns how long it took, in microseconds.
    pub fn reset_port(&self, number: u8) -> Result<u32, PortResetError> {
        let state = self.port(number);
        if state & CONNECTED == 0 {
            return Err(PortResetError::NothingConnected);
        }
        let neutral = |state: u32| state & (PORT_READ_ONLY | PORT_PRESERVED);
        let start = board::microseconds();
        self.write_operational(Self::port_offset(number), neutral(state) | PORT_RESET);
        while self.port(number) & PORT_RESET_CHANGE == 0 {
            if board::microseconds().wrapping_sub(start) > PORT_RESET_WAIT_MICROSECONDS {
                return Err(PortResetError::NeverFinished { state: self.port(number) });
            }
        }
        let took = board::microseconds().wrapping_sub(start);
        self.write_operational(Self::port_offset(number), neutral(self.port(number)) | PORT_RESET_CHANGE);
        Ok(took)
    }

    /// The ports with something plugged in.
    pub fn connected_ports(&self) -> impl Iterator<Item = u8> + '_ {
        (1..=self.capabilities().ports).filter(|&number| self.port(number) & CONNECTED != 0)
    }

    /// Waits until `register` has none of `bits` set, up to the reset's limit.
    fn wait_until_clear(&self, register: usize, bits: u32) -> bool {
        let start = board::microseconds();
        while self.operational(register) & bits != 0 {
            if board::microseconds().wrapping_sub(start) > RESET_WAIT_MICROSECONDS {
                return false;
            }
        }
        true
    }

    /// Resets the controller, as Linux's `xhci_reset` does: only when it's halted, then
    /// waiting for the reset bit to clear and then for it to be ready. Returns how long
    /// that took, in microseconds.
    pub fn reset(&self) -> Result<u32, ResetError> {
        let status = self.operational(USB_STATUS);
        if status == NOTHING_THERE {
            return Err(ResetError::NotThere);
        }
        if status & HALTED == 0 {
            return Err(ResetError::Running);
        }
        let start = board::microseconds();
        self.write_operational(USB_COMMAND, self.operational(USB_COMMAND) & !RUN | HOST_CONTROLLER_RESET);
        if !self.wait_until_clear(USB_COMMAND, HOST_CONTROLLER_RESET) {
            return Err(ResetError::StuckResetting);
        }
        if !self.wait_until_clear(USB_STATUS, NOT_READY) {
            return Err(ResetError::NeverReady);
        }
        Ok(board::microseconds().wrapping_sub(start))
    }
}

pub enum PortResetError {
    NothingConnected,
    /// The reset's change bit never came, with the port as it last read.
    NeverFinished { state: u32 },
}

pub enum ResetError {
    /// Its registers read as all ones.
    NotThere,
    /// It isn't halted, and the spec only allows a reset when it is.
    Running,
    /// The reset bit didn't clear in time.
    StuckResetting,
    /// It reset, but didn't become ready in time.
    NeverReady,
}
