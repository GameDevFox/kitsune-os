//! Joining a WPA2 network, the firmware doing the handshake itself, as the Rust `cyw43`
//! crate has it do: AES, its own supplicant, the passphrase, then the network's name, and
//! the outcome read from the events that follow. Plan 9 does the handshake in a program of
//! its own, `aux/wpa`, so it has nothing to borrow here.

use sdio::Bus;

use crate::events::{Event, SET_SSID};
use crate::link::Link;
use crate::Error;

// The commands.
const SET_INFRASTRUCTURE: u32 = 20;
const SET_AUTHENTICATION: u32 = 22;
const SET_SSID_COMMAND: u32 = 26;
const SET_SECURITY: u32 = 134;
const SET_WPA_AUTHENTICATION: u32 = 165;
const SET_PASSPHRASE: u32 = 268;
// Their values.
const AES: u32 = 0x04;
const INFRASTRUCTURE: u32 = 1;
const OPEN_AUTHENTICATION: u32 = 0;
const WPA2_PSK: u32 = 0x80;
/// Protected management frames: used if the network offers them.
const MFP_CAPABLE: u32 = 1;
/// The firmware's supplicant on, any EAPOL version, and its timeout in milliseconds.
const SUPPLICANT_ON: u32 = 1;
const ANY_EAPOL_VERSION: u32 = u32::MAX;
const SUPPLICANT_TIMEOUT: u32 = 2500;
/// The first BSS configuration, the only one, which `bsscfg:` variables name first.
const FIRST_BSS: u32 = 0;

pub const MOST_PASSPHRASE_BYTES: usize = 64;
pub const LEAST_PASSPHRASE_BYTES: usize = 8;
const PASSPHRASE_INFO_BYTES: usize = 4 + MOST_PASSPHRASE_BYTES;
/// The passphrase's flag that says it's a passphrase rather than a key already derived.
const IS_PASSPHRASE: u16 = 1;
pub const MOST_SSID_BYTES: usize = 32;
const SSID_INFO_BYTES: usize = 4 + MOST_SSID_BYTES;

/// The events a join ends with: authentication, and the firmware's supplicant.
const AUTHENTICATION: u32 = 3;
const SUPPLICANT: u32 = 46;
const STATUS_FAIL: u32 = 1;
const STATUS_NO_NETWORKS: u32 = 3;
/// The supplicant's status while it waits for the network's first handshake message.
const STATUS_WAITING: u32 = 4;
/// The supplicant's status once its keys are in: joined.
const STATUS_KEYED: u32 = 6;

/// The passphrase's payload: its length, a flag, and the passphrase, padded. `None` if it's
/// not 8 to 64 bytes.
pub fn passphrase_info(passphrase: &[u8]) -> Option<[u8; PASSPHRASE_INFO_BYTES]> {
    if !(LEAST_PASSPHRASE_BYTES..=MOST_PASSPHRASE_BYTES).contains(&passphrase.len()) {
        return None;
    }
    let mut info = [0; PASSPHRASE_INFO_BYTES];
    info[..2].copy_from_slice(&(passphrase.len() as u16).to_le_bytes());
    info[2..4].copy_from_slice(&IS_PASSPHRASE.to_le_bytes());
    info[4..4 + passphrase.len()].copy_from_slice(passphrase);
    Some(info)
}

/// The network name's payload: its length, then it, padded. `None` if empty or over 32.
pub fn ssid_info(ssid: &[u8]) -> Option<[u8; SSID_INFO_BYTES]> {
    if ssid.is_empty() || ssid.len() > MOST_SSID_BYTES {
        return None;
    }
    let mut info = [0; SSID_INFO_BYTES];
    info[..4].copy_from_slice(&(ssid.len() as u32).to_le_bytes());
    info[4..4 + ssid.len()].copy_from_slice(ssid);
    Some(info)
}

/// Why a join didn't work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The name or passphrase can't be sent: too long, too short, or empty.
    Unsendable,
    NotFound,
    /// The handshake failed, which a wrong passphrase does.
    WrongPassphrase,
    /// The join failed otherwise, with the event's status.
    Failed(u32),
    /// Nothing said it was over in time.
    TimedOut,
    /// A step failed: the command or variable it set, and how.
    Step(&'static str, Error),
}

/// What `event` says about a join under way: `None` if it isn't over yet.
pub fn outcome(event: &Event) -> Option<Result<(), Failure>> {
    match (event.kind, event.status) {
        (SET_SSID, STATUS_NO_NETWORKS) => Some(Err(Failure::NotFound)),
        (SET_SSID, 0) => None,
        (SET_SSID, status) => Some(Err(Failure::Failed(status))),
        (SUPPLICANT, STATUS_KEYED) => Some(Ok(())),
        (SUPPLICANT, STATUS_WAITING) if event.reason == 0 => None,
        (SUPPLICANT, _) | (AUTHENTICATION, STATUS_FAIL) => Some(Err(Failure::WrongPassphrase)),
        _ => None,
    }
}

fn set_command(link: &mut Link, bus: &mut dyn Bus, command: u32, value: u32) -> Result<(), Error> {
    link.request(bus, command, true, &value.to_le_bytes(), &mut []).map(|_| ())
}

fn set_bss(link: &mut Link, bus: &mut dyn Bus, name: &str, value: u32) -> Result<(), Error> {
    let mut both = [0; 8];
    both[..4].copy_from_slice(&FIRST_BSS.to_le_bytes());
    both[4..].copy_from_slice(&value.to_le_bytes());
    link.set(bus, name, &both)
}

/// Starts joining the WPA2 network `ssid` with `passphrase`, which takes milliseconds;
/// the events that follow, read by `outcome`, say when it's joined or failed, seconds later.
pub fn begin(link: &mut Link, bus: &mut dyn Bus, ssid: &[u8], passphrase: &[u8]) -> Result<(), Failure> {
    let (Some(passphrase), Some(ssid)) = (passphrase_info(passphrase), ssid_info(ssid)) else {
        return Err(Failure::Unsendable);
    };
    let step = |name| move |error| Failure::Step(name, error);
    set_command(link, bus, SET_SECURITY, AES).map_err(step("security"))?;
    set_bss(link, bus, "bsscfg:sup_wpa", SUPPLICANT_ON).map_err(step("sup_wpa"))?;
    set_bss(link, bus, "bsscfg:sup_wpa2_eapver", ANY_EAPOL_VERSION).map_err(step("sup_wpa2_eapver"))?;
    set_bss(link, bus, "bsscfg:sup_wpa_tmo", SUPPLICANT_TIMEOUT).map_err(step("sup_wpa_tmo"))?;
    link.request(bus, SET_PASSPHRASE, true, &passphrase, &mut []).map_err(step("passphrase"))?;
    set_command(link, bus, SET_INFRASTRUCTURE, INFRASTRUCTURE).map_err(step("infrastructure"))?;
    set_command(link, bus, SET_AUTHENTICATION, OPEN_AUTHENTICATION).map_err(step("authentication"))?;
    link.set(bus, "mfp", &MFP_CAPABLE.to_le_bytes()).map_err(step("mfp"))?;
    set_command(link, bus, SET_WPA_AUTHENTICATION, WPA2_PSK).map_err(step("wpa authentication"))?;
    link.request(bus, SET_SSID_COMMAND, true, &ssid, &mut []).map_err(step("ssid"))?;
    Ok(())
}
