//! A USB 2.0 hub, through control transfers on its endpoint 0, as USB 2.0 chapter 11 lays
//! it out: configured, its hub descriptor read, and its ports powered, read and reset.
//! Its status-change endpoint isn't used yet: ports are read when asked. These requests
//! aren't xHCI's, so this would move to a `usb` module beside a second host controller.

use super::rings::Running;
use super::slots::{Device, DeviceError, Request, FULL_SPEED, HIGH_SPEED, LOW_SPEED};
use crate::board;


/// Hub class requests, USB 2.0 section 11.24: to the hub itself, or to one of its ports
/// (the "other" recipient), with the port's number as the index.
const CLASS_DEVICE_IN: u8 = 0xA0;
const CLASS_PORT_IN: u8 = 0xA3;
const CLASS_PORT_OUT: u8 = 0x23;
const GET_STATUS: u8 = 0;
const CLEAR_FEATURE: u8 = 1;
const SET_FEATURE: u8 = 3;
const GET_DESCRIPTOR: u8 = 6;
/// The hub descriptor's type, in the value's high byte.
const HUB_DESCRIPTOR: u16 = 0x29 << 8;
/// Its fields, section 11.23.2.1, and enough bytes for a hub of up to 8 ports.
const HUB_DESCRIPTOR_BYTES: usize = 9;
const PORTS_AT: usize = 2;
const CHARACTERISTICS_AT: usize = 3;
const POWER_GOOD_AT: usize = 5;
const POWER_GOOD_UNIT_MILLISECONDS: u32 = 2;
/// Port features, section 11.24.2.
const PORT_RESET: u16 = 4;
const PORT_POWER: u16 = 8;
const CHANGE_CONNECTION: u16 = 16;
const CHANGE_RESET: u16 = 20;
/// A port's status: the first two bytes of GET_STATUS, then two of changes.
const PORT_STATUS_BYTES: usize = 4;
const CONNECTED: u16 = 1 << 0;
const ENABLED: u16 = 1 << 1;
const POWERED: u16 = 1 << 8;
const LOW_SPEED_BIT: u16 = 1 << 9;
const HIGH_SPEED_BIT: u16 = 1 << 10;
const RESET_CHANGED: u16 = 1 << 4;
const CONNECTION_CHANGED: u16 = 1 << 0;

/// USB 2.0's debounce, TATTDB, after power before a connection can be trusted.
const DEBOUNCE_MILLISECONDS: u32 = 100;
/// USB 2.0's reset recovery, TRSTRCY, 10 ms after a reset before a device must answer,
/// plus the 40 ms more Linux's `hub_port_reset` gives, as real devices need it: without
/// any, the Xbox controller sometimes failed Address Device with a transaction error.
const RESET_RECOVERY_MILLISECONDS: u32 = 50;
/// Far longer than a port reset's 10 to 20 ms.
const RESET_WAIT_MILLISECONDS: u32 = 500;
const MICROSECONDS_PER_MILLISECOND: u32 = 1000;

fn wait_milliseconds(milliseconds: u32) {
    let start = board::microseconds();
    while board::microseconds().wrapping_sub(start) < milliseconds * MICROSECONDS_PER_MILLISECOND {}
}

pub struct Hub {
    pub ports: u8,
    pub characteristics: u16,
    pub power_good_milliseconds: u32,
}

#[derive(Clone, Copy)]
pub struct PortStatus {
    pub status: u16,
    pub change: u16,
}

impl PortStatus {
    pub fn connected(&self) -> bool {
        self.status & CONNECTED != 0
    }

    /// Whether something was connected or disconnected since the change was last cleared,
    /// which `reset_port` does.
    pub fn connection_changed(&self) -> bool {
        self.change & CONNECTION_CHANGED != 0
    }

    pub fn enabled(&self) -> bool {
        self.status & ENABLED != 0
    }

    pub fn powered(&self) -> bool {
        self.status & POWERED != 0
    }

    /// The xHCI speed ID for what's on the port, once it's enabled, after a reset.
    pub fn speed_id(&self) -> u32 {
        if self.status & LOW_SPEED_BIT != 0 {
            LOW_SPEED
        } else if self.status & HIGH_SPEED_BIT != 0 {
            HIGH_SPEED
        } else {
            FULL_SPEED
        }
    }

    /// Only meaningful once the port is enabled, after a reset.
    pub fn speed(&self) -> &'static str {
        if self.status & LOW_SPEED_BIT != 0 {
            "low speed"
        } else if self.status & HIGH_SPEED_BIT != 0 {
            "high speed"
        } else {
            "full speed"
        }
    }
}

fn port_request(request_type: u8, request: u8, value: u16, port: u8) -> Request {
    Request { request_type, request, value, index: u16::from(port) }
}

pub fn descriptor(running: &mut Running, hub: &mut Device) -> Result<Hub, DeviceError> {
    let mut bytes = [0u8; HUB_DESCRIPTOR_BYTES];
    let request = Request { request_type: CLASS_DEVICE_IN, request: GET_DESCRIPTOR, value: HUB_DESCRIPTOR, index: 0 };
    running.control_in(hub, request, &mut bytes)?;
    Ok(Hub {
        ports: bytes[PORTS_AT],
        characteristics: u16::from_le_bytes([bytes[CHARACTERISTICS_AT], bytes[CHARACTERISTICS_AT + 1]]),
        power_good_milliseconds: u32::from(bytes[POWER_GOOD_AT]) * POWER_GOOD_UNIT_MILLISECONDS,
    })
}

/// Powers every port, then waits for the power to be good and for connections to settle.
pub fn power_ports(running: &mut Running, device: &mut Device, hub: &Hub) -> Result<(), DeviceError> {
    for port in 1..=hub.ports {
        running.control_out(device, port_request(CLASS_PORT_OUT, SET_FEATURE, PORT_POWER, port))?;
    }
    wait_milliseconds(hub.power_good_milliseconds + DEBOUNCE_MILLISECONDS);
    Ok(())
}

pub fn port_status(running: &mut Running, hub: &mut Device, port: u8) -> Result<PortStatus, DeviceError> {
    let mut bytes = [0u8; PORT_STATUS_BYTES];
    running.control_in(hub, port_request(CLASS_PORT_IN, GET_STATUS, 0, port), &mut bytes)?;
    Ok(PortStatus { status: u16::from_le_bytes([bytes[0], bytes[1]]), change: u16::from_le_bytes([bytes[2], bytes[3]]) })
}

pub fn clear_connection_change(running: &mut Running, hub: &mut Device, port: u8) -> Result<(), DeviceError> {
    running.control_out(hub, port_request(CLASS_PORT_OUT, CLEAR_FEATURE, CHANGE_CONNECTION, port))
}

/// Resets a port, which enables it and settles the speed of what's on it, then clears the
/// reset and connection changes, and gives the device time to recover. Returns the status
/// after, and whether the reset finished.
pub fn reset_port(running: &mut Running, hub: &mut Device, port: u8) -> Result<(PortStatus, bool), DeviceError> {
    running.control_out(hub, port_request(CLASS_PORT_OUT, SET_FEATURE, PORT_RESET, port))?;
    let start = board::microseconds();
    let mut status = port_status(running, hub, port)?;
    while status.change & RESET_CHANGED == 0 {
        if board::microseconds().wrapping_sub(start) > RESET_WAIT_MILLISECONDS * MICROSECONDS_PER_MILLISECOND {
            return Ok((status, false));
        }
        status = port_status(running, hub, port)?;
    }
    for change in [CHANGE_RESET, CHANGE_CONNECTION] {
        running.control_out(hub, port_request(CLASS_PORT_OUT, CLEAR_FEATURE, change, port))?;
    }
    wait_milliseconds(RESET_RECOVERY_MILLISECONDS);
    Ok((port_status(running, hub, port)?, true))
}
