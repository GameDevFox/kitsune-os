//! Every clock the firmware knows, at the rate it set and the rate it measures.

use crate::board;

const HZ_PER_MHZ: u32 = 1_000_000;
const HZ_PER_KHZ: u32 = 1_000;
const KHZ_PER_MHZ: u32 = HZ_PER_MHZ / HZ_PER_KHZ;

/// Writes a rate in MHz, to the nearest kHz, as there's no floating point.
struct Mhz(u32);

impl core::fmt::Display for Mhz {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        let khz = self.0 / HZ_PER_KHZ;
        write!(formatter, "{}.{:03} MHz", khz / KHZ_PER_MHZ, khz % KHZ_PER_MHZ)
    }
}

/// Prints each clock's set and measured rates, one to a line.
pub fn report() {
    println!("Clocks, as set and as measured by the firmware:");
    for (id, name) in board::FIRMWARE_CLOCKS {
        match board::clock_rates(id) {
            (Some(0), Some(0)) => println!("{name}: stopped"),
            (Some(set), Some(measured)) => println!("{name}: {}, measured {}", Mhz(set), Mhz(measured)),
            (set, measured) => println!("{name}: set {set:?}, measured {measured:?} Hz"),
        }
    }
}
