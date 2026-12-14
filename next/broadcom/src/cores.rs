//! The chip's cores, from its enumeration ROM: a list of 32-bit entries, each with its kind
//! in its low 4 bits. A component's two entries give a core's ID and revision; the address
//! entries after it give the core's regions, its registers, or, when the entry's type bits
//! say so, its wrapper, which resets and halts it. Read as Plan 9's `corescan` reads it.

/// The cores the firmware load needs, by their IDs.
pub const CHIP_COMMON: u16 = 0x800;
pub const RADIO: u16 = 0x812;
pub const RAM: u16 = 0x80e;
pub const SDIO: u16 = 0x829;
pub const ARM_CM3: u16 = 0x82a;
pub const ARM_CR4: u16 = 0x83e;

/// How much of the ROM to read: more than the chip's list needs.
pub const ROM_BYTES: usize = 512;

const WORD_BYTES: usize = 4;
const KIND_MASK: u8 = 0xf;
const COMPONENT: u8 = 0x1;
const ADDRESS: u8 = 0x5;
const END: u8 = 0xf;
/// An address entry's type: 0 is the core's own registers, others a wrapper or bridge.
const TYPE_MASK: u8 = 0xc0;
const CORE_ID_MASK: u16 = 0xfff;
/// A region's address is its entry's top 20 bits, as regions are 4 KB aligned.
const ADDRESS_MASK: u32 = !0xfff;

/// One region of one core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub core: u16,
    pub revision: u8,
    pub address: u32,
    /// The core's wrapper, rather than its registers. A bridge counts too, as Plan 9 has it:
    /// anything that isn't the core's own registers.
    pub wrapper: bool,
}

/// The regions `rom` lists, in order, up to its end entry.
pub fn regions(rom: &[u8]) -> impl Iterator<Item = Region> + '_ {
    let mut at = 0;
    let (mut core, mut revision) = (0, 0);
    core::iter::from_fn(move || {
        while at + WORD_BYTES <= rom.len() {
            let entry = &rom[at..at + WORD_BYTES];
            at += WORD_BYTES;
            match entry[0] & KIND_MASK {
                END => return None,
                // Only a component whose second entry follows: the second has the revision.
                COMPONENT if rom.get(at).is_some_and(|next| next & KIND_MASK == COMPONENT) => {
                    core = u16::from_le_bytes([entry[1], entry[2]]) & CORE_ID_MASK;
                    revision = rom.get(at + WORD_BYTES - 1).copied().unwrap_or(0);
                    at += WORD_BYTES;
                }
                ADDRESS => {
                    let address = u32::from_le_bytes(entry.try_into().ok()?) & ADDRESS_MASK;
                    return Some(Region { core, revision, address, wrapper: entry[0] & TYPE_MASK != 0 });
                }
                _ => {}
            }
        }
        None
    })
}

/// The first region of `core`'s, its wrapper or its registers, in `rom`.
pub fn find(rom: &[u8], core: u16, wrapper: bool) -> Option<Region> {
    regions(rom).find(|region| region.core == core && region.wrapper == wrapper)
}
