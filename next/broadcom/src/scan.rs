//! Scanning for networks: the `escan` parameters that start it, Plan 9's but for its channel
//! list, left empty so the firmware scans every channel it has, 5 GHz too, as Linux's
//! `brcmfmac` asks; and each network the scan reports, from its result's BSS information, the
//! layout Plan 9's `addscan` reads.

/// The command that picks an active scan, with 0, rather than a passive one.
pub const SET_PASSIVE_SCAN: u32 = 49;
/// The command that brings the radio up.
pub const UP: u32 = 2;

const ESCAN_BYTES: usize = 4 + 2 + 2 + 4 + 32 + 6 + 1 + 1 + 4 * 4 + 2 + 2 + 32 + 4;
const ACTION_START: u16 = 1;
const SYNC_ID: u16 = 0x1234;
/// Any network, as a scan with no SSID and the broadcast BSSID.
const BSS_ANY: u8 = 2;
const BROADCAST: [u8; 6] = [0xff; 6];
/// The firmware's defaults for probes and times.
const DEFAULT: u32 = u32::MAX;
/// No channels listed: all of them.
const ALL_CHANNELS: u16 = 0;
const SSIDS: u16 = 1;

/// The `escan` value that starts a scan of every channel for any network.
pub fn escan_parameters() -> [u8; ESCAN_BYTES] {
    let mut out = [0; ESCAN_BYTES];
    let mut at = 0;
    let mut put = |bytes: &[u8]| {
        out[at..at + bytes.len()].copy_from_slice(bytes);
        at += bytes.len();
    };
    put(&1u32.to_le_bytes());
    put(&ACTION_START.to_le_bytes());
    put(&SYNC_ID.to_le_bytes());
    put(&[0; 4 + 32]);
    put(&BROADCAST);
    put(&[BSS_ANY, 0]);
    for _ in 0..4 {
        put(&DEFAULT.to_le_bytes());
    }
    put(&ALL_CHANNELS.to_le_bytes());
    put(&SSIDS.to_le_bytes());
    out
}

/// How a network is secured, as its beacon says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Security {
    Open,
    Wep,
    Wpa,
    Wpa2,
}

pub const SSID_BYTES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Network {
    pub ssid: [u8; SSID_BYTES],
    pub ssid_length: usize,
    pub bssid: [u8; 6],
    pub channel: u8,
    /// The signal's strength, in dBm.
    pub signal: i16,
    pub security: Security,
}

impl Network {
    pub fn ssid(&self) -> &[u8] {
        &self.ssid[..self.ssid_length]
    }
}

/// What a scan result event holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    Network(Network),
    /// The scan's over.
    Done,
}

// The result's header, then the BSS information's fields.
const RESULT_HEADER_BYTES: usize = 12;
const BSS_COUNT: usize = 10;
const BSSID: usize = 8;
const CAPABILITY: usize = 16;
const SSID_LENGTH: usize = 18;
const SSID: usize = 19;
const CHANSPEC: usize = 72;
const IE_OFFSET: usize = 0x74;
const IE_LENGTH: usize = 0x78;
const SIGNAL: usize = 78;
const BSS_MINIMUM_BYTES: usize = IE_LENGTH + 4;
const PRIVACY: u16 = 1 << 4;
const CHANNEL_MASK: u16 = 0xff;
// Information elements: the RSN one says WPA2; a vendor one with Microsoft's WPA OUI, WPA.
const RSN: u8 = 0x30;
const VENDOR: u8 = 0xdd;
const WPA_OUI: [u8; 4] = [0x00, 0x50, 0xf2, 0x01];

fn le16(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn le32(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
}

/// The information elements in `elements`, as tag and body, until one runs past the end.
pub fn elements(elements: &[u8]) -> impl Iterator<Item = (u8, &[u8])> {
    let mut at = 0;
    core::iter::from_fn(move || {
        let (&tag, &length) = (elements.get(at)?, elements.get(at + 1)?);
        let body = elements.get(at + 2..at + 2 + usize::from(length))?;
        at += 2 + usize::from(length);
        Some((tag, body))
    })
}

/// What a scan result event's `data` holds, or `None` if it makes no sense.
pub fn result(data: &[u8]) -> Option<Found> {
    if data.len() < RESULT_HEADER_BYTES || le32(data, 0) > data.len() {
        return None;
    }
    if le16(data, BSS_COUNT) == 0 {
        return Some(Found::Done);
    }
    let bss = data.get(RESULT_HEADER_BYTES..).filter(|bss| bss.len() >= BSS_MINIMUM_BYTES)?;
    let ssid_length = usize::from(bss[SSID_LENGTH]).min(SSID_BYTES);
    let mut ssid = [0; SSID_BYTES];
    ssid[..ssid_length].copy_from_slice(&bss[SSID..SSID + ssid_length]);
    let ies = bss.get(le32(bss, IE_OFFSET)..le32(bss, IE_OFFSET) + le32(bss, IE_LENGTH))?;
    let security = if elements(ies).any(|(tag, _)| tag == RSN) {
        Security::Wpa2
    } else if elements(ies).any(|(tag, body)| tag == VENDOR && body.len() > WPA_OUI.len() && body.starts_with(&WPA_OUI)) {
        Security::Wpa
    } else if le16(bss, CAPABILITY) & PRIVACY != 0 {
        Security::Wep
    } else {
        Security::Open
    };
    Some(Found::Network(Network {
        ssid,
        ssid_length,
        bssid: bss[BSSID..BSSID + 6].try_into().ok()?,
        channel: (le16(bss, CHANSPEC) & CHANNEL_MASK) as u8,
        signal: le16(bss, SIGNAL) as i16,
        security,
    }))
}

/// Adds `network` to `found`, or a stronger signal for one already there, keeping them
/// strongest first, and dropping the weakest when they're full.
pub fn keep(found: &mut [Option<Network>], network: Network) {
    let signal = |slot: &Option<Network>| slot.map_or(i16::MIN, |network| network.signal);
    if let Some(slot) = found.iter_mut().find(|slot| slot.is_some_and(|known| known.bssid == network.bssid)) {
        if signal(slot) >= network.signal {
            return;
        }
        *slot = None;
    }
    if let Some(weakest) = found.iter_mut().min_by_key(|slot| signal(slot)).filter(|slot| signal(slot) < network.signal) {
        *weakest = Some(network);
    }
    found.sort_unstable_by_key(|slot| core::cmp::Reverse(signal(slot)));
}
