//! The Pi's Wi-Fi chip, a Broadcom (now Cypress) CYW43455, over SDIO: its backplane, the
//! cores on it, and in time its firmware and the protocol to talk to it. The `sdio` crate is
//! the bus; this is the chip, decided on the host and carried out by the kernel. The steps
//! follow Plan 9's `ether4330`, the smallest driver for it, after Linux's `brcmfmac`.
#![cfg_attr(not(test), no_std)]

pub mod backplane;
pub mod clock;
pub mod control;
pub mod data;
pub mod cores;
pub mod events;
pub mod firmware;
pub mod join;
pub mod link;
pub mod scan;
pub mod settings;
pub mod wrapper;

/// Why something on the chip failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Bus(sdio::Error),
    /// A clock never became available: the slow one, ALP, or the fast one, HT, with the
    /// clock register's last value.
    NoSlowClock(u8),
    NoFastClock(u8),
    /// A core's wrapper never left or entered reset, at this address.
    CoreStuck(u32),
    /// The firmware read back differently, from this offset in it.
    Mismatch(usize),
    /// The settings don't fit in the RAM, or the RAM's banks make no sense; or a command
    /// doesn't fit in a frame.
    TooBig,
    /// A frame's header made no sense.
    BadFrame,
    /// No answer to a command came in time.
    NoAnswer,
    /// The firmware refused a command, with its status.
    Refused(i32),
}

impl From<sdio::Error> for Error {
    fn from(error: sdio::Error) -> Self {
        Self::Bus(error)
    }
}
