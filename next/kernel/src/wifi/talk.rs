//! The first words with the running firmware: its regulatory data, from the card, then its
//! MAC address and its version, as Plan 9's `reguload` and `wlinit` begin.

use broadcom::control::{clm_piece, CLM_HEADER_BYTES, CLM_PIECE_BYTES};
use broadcom::link::Link;

use super::firmware::Failure;
use crate::board::sdio::Controller;
use crate::taiga;

const REGULATORY: &[u8] = b"wifi-regulatory.clm";
/// Room for the regulatory data, which is about 3 KB.
const MOST_REGULATORY_BYTES: usize = 16 * 1024;
const MAC_BYTES: usize = 6;
const MOST_VERSION_BYTES: usize = 128;
/// Room for the firmware's capabilities, a list of words.
const MOST_CAPABILITY_BYTES: usize = 512;
const STATUS_BYTES: usize = 4;

/// What the firmware said.
pub struct Hello {
    pub mac: [u8; MAC_BYTES],
    pub version: [u8; MOST_VERSION_BYTES],
    /// What the firmware can do, as words separated by spaces.
    pub capabilities: [u8; MOST_CAPABILITY_BYTES],
    /// The regulatory data's status once loaded, where 0 is fine.
    pub regulatory: u32,
}

impl Hello {
    /// The version, up to its first newline or NUL.
    pub fn version(&self) -> &str {
        text(&self.version)
    }

    pub fn capabilities(&self) -> &str {
        text(&self.capabilities)
    }
}

/// `bytes` up to the first newline or NUL, as text.
fn text(bytes: &[u8]) -> &str {
    let end = bytes.iter().position(|&byte| byte == b'\n' || byte == 0).unwrap_or(bytes.len());
    core::str::from_utf8(&bytes[..end]).unwrap_or("not text")
}

/// Loads the regulatory data, then asks for the MAC address and version.
pub fn hello(controller: &mut Controller, link: &mut Link) -> Result<Hello, Failure> {
    let mut blob = [0; MOST_REGULATORY_BYTES];
    let length = taiga::read(REGULATORY, &mut blob).ok_or(Failure::NoFile("wifi-regulatory.clm"))?;
    let mut piece = [0; CLM_HEADER_BYTES + CLM_PIECE_BYTES];
    let mut offset = 0;
    loop {
        let (size, last) = clm_piece(&mut piece, &blob[..length], offset).ok_or(Failure::NoFile("wifi-regulatory.clm"))?;
        link.set(controller, "clmload", &piece[..size])?;
        if last {
            break;
        }
        offset += CLM_PIECE_BYTES;
    }
    let mut status = [0; STATUS_BYTES];
    link.get(controller, "clmload_status", &mut status)?;
    let mut hello = Hello { mac: [0; MAC_BYTES], version: [0; MOST_VERSION_BYTES], capabilities: [0; MOST_CAPABILITY_BYTES], regulatory: u32::from_le_bytes(status) };
    link.get(controller, "cur_etheraddr", &mut hello.mac)?;
    link.get(controller, "ver", &mut hello.version)?;
    link.get(controller, "cap", &mut hello.capabilities)?;
    Ok(hello)
}
