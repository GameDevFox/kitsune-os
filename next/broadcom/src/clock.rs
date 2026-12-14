//! The chip's clocks, through function 1's clock register: ALP, the slow one it runs its
//! backplane on to start, then HT, the fast one the firmware runs on. As Plan 9's `sbinit`,
//! `fwload` and `sbenable` set them.

use sdio::{read_byte, write_byte, Bus};

use crate::Error;

const BACKPLANE: u32 = 1;
const CLOCK: u32 = 0x1_000e;
const PULL_UPS: u32 = 0x1_000f;
const FORCE_ALP: u8 = 0x01;
const FORCE_HT: u8 = 0x02;
const REQUEST_ALP: u8 = 0x08;
const REQUEST_HT: u8 = 0x10;
/// The host asks for clocks, not the chip's own hardware.
const NO_HARDWARE_REQUEST: u8 = 0x20;
const ALP_AVAILABLE: u8 = 0x40;
const HT_AVAILABLE: u8 = 0x80;

/// Plan 9's waits: before asking, while ALP comes, after forcing it, and before asking HT.
const SETTLE_MICROSECONDS: u32 = 10;
const ALP_POLL_MICROSECONDS: u32 = 10;
const ALP_FORCED_MICROSECONDS: u32 = 65;
const HT_SETTLE_MICROSECONDS: u32 = 1_000;
/// Plan 9 waits for ALP forever; this gives it 100 ms. HT gets Plan 9's 5 seconds.
const MOST_ALP_POLLS: usize = 10_000;
const HT_POLL_MICROSECONDS: u32 = 100_000;
const MOST_HT_POLLS: usize = 50;
const HT_FORCED_MICROSECONDS: u32 = 10_000;

fn wait_for(bus: &mut dyn Bus, ready: u8, polls: usize, every: u32) -> Result<Option<u8>, Error> {
    let mut clock = 0;
    for _ in 0..polls {
        clock = read_byte(bus, BACKPLANE, CLOCK)?;
        if clock & ready != 0 {
            return Ok(None);
        }
        bus.wait_microseconds(every);
    }
    Ok(Some(clock))
}

/// Has the chip run its backplane on ALP, the host holding it on, and turns off function
/// 1's pull-ups, as the Pi has its own.
pub fn start_slow(bus: &mut dyn Bus) -> Result<(), Error> {
    write_byte(bus, BACKPLANE, CLOCK, 0)?;
    bus.wait_microseconds(SETTLE_MICROSECONDS);
    write_byte(bus, BACKPLANE, CLOCK, NO_HARDWARE_REQUEST | REQUEST_ALP)?;
    if let Some(clock) = wait_for(bus, ALP_AVAILABLE | HT_AVAILABLE, MOST_ALP_POLLS, ALP_POLL_MICROSECONDS)? {
        return Err(Error::NoSlowClock(clock));
    }
    write_byte(bus, BACKPLANE, CLOCK, NO_HARDWARE_REQUEST | FORCE_ALP)?;
    bus.wait_microseconds(ALP_FORCED_MICROSECONDS);
    write_byte(bus, BACKPLANE, PULL_UPS, 0)?;
    Ok(())
}

/// Asks for ALP again, as the firmware load does before writing the RAM.
pub fn request_slow(bus: &mut dyn Bus) -> Result<(), Error> {
    write_byte(bus, BACKPLANE, CLOCK, REQUEST_ALP)?;
    match wait_for(bus, ALP_AVAILABLE, MOST_ALP_POLLS, ALP_POLL_MICROSECONDS)? {
        Some(clock) => Err(Error::NoSlowClock(clock)),
        None => Ok(()),
    }
}

/// Asks for HT, which only comes once the firmware runs, then holds it on.
pub fn start_fast(bus: &mut dyn Bus) -> Result<(), Error> {
    request_fast(bus)?;
    if let Some(clock) = wait_for(bus, HT_AVAILABLE, MOST_HT_POLLS, HT_POLL_MICROSECONDS)? {
        return Err(Error::NoFastClock(clock));
    }
    hold_fast(bus)
}

/// Asks for HT, which only comes once the firmware runs: about 100 ms after it's released.
/// For a caller that can't wait, with `fast_ready` then `hold_fast`, as `start_fast` does.
pub fn request_fast(bus: &mut dyn Bus) -> Result<(), Error> {
    write_byte(bus, BACKPLANE, CLOCK, 0)?;
    bus.wait_microseconds(HT_SETTLE_MICROSECONDS);
    write_byte(bus, BACKPLANE, CLOCK, REQUEST_HT)?;
    Ok(())
}

/// Whether HT's come, once asked for.
pub fn fast_ready(bus: &mut dyn Bus) -> Result<bool, Error> {
    Ok(read_byte(bus, BACKPLANE, CLOCK)? & HT_AVAILABLE != 0)
}

/// Holds HT on, once it's come.
pub fn hold_fast(bus: &mut dyn Bus) -> Result<(), Error> {
    let clock = read_byte(bus, BACKPLANE, CLOCK)?;
    write_byte(bus, BACKPLANE, CLOCK, clock | FORCE_HT)?;
    bus.wait_microseconds(HT_FORCED_MICROSECONDS);
    Ok(())
}
