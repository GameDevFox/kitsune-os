//! Function 0's registers, the CCCR, and the card's information structure, the CIS: a chain
//! of tuples, each a code, the length of its body, then the body, read a byte at a time by
//! CMD52. The one wanted here says who made the card and which card it is.

use crate::{read_byte, Bus, Error};

const COMMON: u32 = 0;
/// The CCCR's revision byte, and where the common CIS starts, 3 bytes, lowest first.
pub const REVISION: u32 = 0x00;
const CIS_POINTER: u32 = 0x09;
const POINTER_BYTES: u32 = 3;
const MANUFACTURER_ID: u8 = 0x20;
const END: u8 = 0xff;
/// A tuple with no body, which has no length byte either.
const NULL: u8 = 0x00;
/// More than a real CIS has, so a bad one can't keep it reading forever.
const MOST_TUPLES: usize = 64;

/// Who made the card, and which it is, by their IDs: Broadcom's is `0x02d0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    pub manufacturer: u16,
    pub card: u16,
}

/// Where the common CIS starts.
pub fn cis_start(bus: &mut dyn Bus) -> Result<u32, Error> {
    let mut start = 0;
    for byte in 0..POINTER_BYTES {
        start |= u32::from(read_byte(bus, COMMON, CIS_POINTER + byte)?) << (byte * u8::BITS);
    }
    Ok(start)
}

/// The card's identity, from its common CIS's manufacturer tuple, if it has one.
pub fn identity(bus: &mut dyn Bus) -> Result<Option<Identity>, Error> {
    let mut at = cis_start(bus)?;
    for _ in 0..MOST_TUPLES {
        let code = read_byte(bus, COMMON, at)?;
        match code {
            END => return Ok(None),
            NULL => {
                at += 1;
                continue;
            }
            _ => {}
        }
        let length = read_byte(bus, COMMON, at + 1)?;
        let body = at + 2;
        if code == MANUFACTURER_ID {
            let word = |bus: &mut dyn Bus, from: u32| -> Result<u16, Error> { Ok(u16::from(read_byte(bus, COMMON, from)?) | u16::from(read_byte(bus, COMMON, from + 1)?) << u8::BITS) };
            return Ok(Some(Identity { manufacturer: word(bus, body)?, card: word(bus, body + 2)? }));
        }
        at = body + u32::from(length);
    }
    Ok(None)
}
