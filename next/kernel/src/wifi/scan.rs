//! The radio brought up, as far as Plan 9's `wlinit` goes before joining; and scanning for
//! networks, an escan, its results collected as they come, each network once.

use broadcom::events::{self, Event, PARTIAL, SCAN_RESULT, SUCCESS};
use broadcom::link::Link;
use broadcom::scan::{self, escan_parameters, keep, Found, Network, SET_PASSIVE_SCAN, UP};

use super::firmware::Failure;
use crate::board::sdio::Controller;

/// More networks than a scan here finds; the weakest are dropped past this.
pub const MOST_NETWORKS: usize = 32;
/// How long a scan may take: every channel, both bands, takes a few seconds.
const SCAN_MILLISECONDS: usize = 10_000;
const OFF: [u8; 4] = 0u32.to_le_bytes();
/// The command that sets power saving; off, as Plan 9 has it for this chip.
const SET_POWER_SAVING: u32 = 0x56;

/// The networks found, strongest first.
pub struct Networks {
    pub found: [Option<Network>; MOST_NETWORKS],
    /// Whether the scan said it was done, rather than running out of time.
    pub finished: bool,
}

/// Brings the radio up, with the events wanted, ready to scan or join.
pub fn up(controller: &mut Controller, link: &mut Link) -> Result<(), Failure> {
    // One frame at a time, not several glommed into one.
    link.set(controller, "bus:txglom", &OFF)?;
    link.set(controller, "event_msgs", &events::mask())?;
    link.request(controller, SET_POWER_SAVING, true, &OFF, &mut [])?;
    link.request(controller, UP, true, &OFF, &mut [])?;
    Ok(())
}

/// Scans every channel, on both bands, handing `others` the other events met meanwhile.
pub fn scan(controller: &mut Controller, link: &mut Link, others: &mut dyn FnMut(&Event)) -> Result<Networks, Failure> {
    // 0 is an active scan, asking each channel, rather than only listening.
    link.request(controller, SET_PASSIVE_SCAN, true, &OFF, &mut [])?;
    link.set(controller, "escan", &escan_parameters())?;
    let mut networks = Networks { found: [None; MOST_NETWORKS], finished: false };
    while let Some(event) = link.next_event(controller, SCAN_MILLISECONDS)? {
        if event.kind != SCAN_RESULT {
            others(&event);
            continue;
        }
        match (event.status, scan::result(event.data)) {
            (PARTIAL, Some(Found::Network(network))) => keep(&mut networks.found, network),
            (SUCCESS, _) | (_, Some(Found::Done)) => {
                networks.finished = true;
                break;
            }
            _ => {}
        }
    }
    Ok(networks)
}
