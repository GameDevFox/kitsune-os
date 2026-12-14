//! A core's wrapper, which holds it in reset and sets its control bits: halting the ARM
//! while its firmware loads, and resetting the radio. Plan 9's `sbdisable` and `sbreset`,
//! with a limit on each wait.

use sdio::Bus;

use crate::backplane::{read_u32, write_u32};
use crate::Error;

const IO_CONTROL: u32 = 0x408;
const RESET_CONTROL: u32 = 0x800;
const IN_RESET: u32 = 1;
/// The core's clock on, and forced on.
const CLOCK: u32 = 0b01;
const FORCE_GATED_CLOCK: u32 = 0b10;

/// The ARM's control bit that halts it.
pub const CPU_HALT: u32 = 0x20;
/// The radio's: its PHY in reset, then its PHY's clock, as Plan 9 and `brcmfmac` reset it.
pub const PHY_RESET: u32 = 0x08;
pub const PHY_CLOCK: u32 = 0x04;

const RESET_MICROSECONDS: u32 = 10;
const RELEASE_MICROSECONDS: u32 = 40;
const MOST_POLLS: usize = 1_000;

/// Puts the core in reset, with control bits `before` while it goes in, and `after` once
/// it's there.
pub fn disable(bus: &mut dyn Bus, wrapper: u32, before: u32, after: u32) -> Result<(), Error> {
    if read_u32(bus, wrapper + RESET_CONTROL)? & IN_RESET == 0 {
        write_u32(bus, wrapper + IO_CONTROL, CLOCK | FORCE_GATED_CLOCK | before)?;
        read_u32(bus, wrapper + IO_CONTROL)?;
        write_u32(bus, wrapper + RESET_CONTROL, IN_RESET)?;
        let mut polls = 0;
        loop {
            bus.wait_microseconds(RESET_MICROSECONDS);
            if read_u32(bus, wrapper + RESET_CONTROL)? & IN_RESET != 0 {
                break;
            }
            polls += 1;
            if polls == MOST_POLLS {
                return Err(Error::CoreStuck(wrapper));
            }
        }
    }
    write_u32(bus, wrapper + IO_CONTROL, CLOCK | FORCE_GATED_CLOCK | after)?;
    read_u32(bus, wrapper + IO_CONTROL)?;
    Ok(())
}

/// Puts the core through reset, as `disable`, then takes it out with control bits `after`,
/// its clock on.
pub fn reset(bus: &mut dyn Bus, wrapper: u32, before: u32, after: u32) -> Result<(), Error> {
    disable(bus, wrapper, before, after)?;
    let mut polls = 0;
    while read_u32(bus, wrapper + RESET_CONTROL)? & IN_RESET != 0 {
        if polls == MOST_POLLS {
            return Err(Error::CoreStuck(wrapper));
        }
        polls += 1;
        write_u32(bus, wrapper + RESET_CONTROL, 0)?;
        bus.wait_microseconds(RELEASE_MICROSECONDS);
    }
    write_u32(bus, wrapper + IO_CONTROL, CLOCK | after)?;
    read_u32(bus, wrapper + IO_CONTROL)?;
    Ok(())
}
