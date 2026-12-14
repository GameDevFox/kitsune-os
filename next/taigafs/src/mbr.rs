//! TaigaFS's partition in a card's MBR: found by its type, or placed in the second half of
//! the space after the partitions already there, leaving the first half for a FAT32 data
//! partition later. This only works out the new block 0; the caller reads and writes it.

use crate::{Block, BLOCK_BYTES};

/// Set aside for alternative OS development, so nothing else claims it.
pub const TAIGA_TYPE: u8 = 0x7F;
/// Partitions start on 4 MiB boundaries, as SD cards' erase blocks are laid out by.
pub const ALIGNMENT_BLOCKS: u32 = 8192;

/// Where the four entries start, which run to the signature at the end.
pub const TABLE_AT: usize = 446;
const ENTRY_BYTES: usize = 16;
const ENTRIES: usize = 4;
const TYPE_AT: usize = 4;
const START_AT: usize = 8;
const SIZE_AT: usize = 12;
/// Where the entry's first and last blocks would be given as cylinder, head and sector.
const FIRST_CHS_AT: usize = 1;
const LAST_CHS_AT: usize = 5;
/// What fdisk writes there for a block past where those can reach, which a card's are.
const CHS_PAST_REACH: [u8; 3] = [0xFE, 0xFF, 0xFF];
const SIGNATURE_AT: usize = 510;
const SIGNATURE: [u8; 2] = [0x55, 0xAA];
const WORD: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub first_block: u32,
    pub blocks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MbrError {
    /// Block 0 doesn't end with the MBR's signature.
    NoTable,
    /// All four entries are taken.
    NoFreeEntry,
    /// Too little space after the partitions there for half of it to hold a volume.
    NoRoom,
}

fn entry(block: &Block, index: usize) -> &[u8] {
    &block[TABLE_AT + index * ENTRY_BYTES..][..ENTRY_BYTES]
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + WORD].try_into().unwrap())
}

fn is_empty(bytes: &[u8]) -> bool {
    bytes.iter().all(|&byte| byte == 0)
}

fn check(block: &Block) -> Result<(), MbrError> {
    if block[SIGNATURE_AT..SIGNATURE_AT + SIGNATURE.len()] == SIGNATURE { Ok(()) } else { Err(MbrError::NoTable) }
}

/// TaigaFS's partition, if the table has one.
///
/// # Errors
/// If it isn't an MBR.
pub fn find(block: &Block) -> Result<Option<Place>, MbrError> {
    check(block)?;
    Ok((0..ENTRIES).map(|index| entry(block, index)).find(|bytes| bytes[TYPE_AT] == TAIGA_TYPE).map(|bytes| Place {
        first_block: word(bytes, START_AT),
        blocks: word(bytes, SIZE_AT),
    }))
}

/// Adds TaigaFS's partition to `block`, an MBR, on a card of `card_blocks`: in the first
/// free entry, from halfway through the space after the last partition, rounded up to a
/// boundary, to the card's end. Changes nothing else, and nothing at all on an error.
///
/// # Errors
/// If it isn't an MBR, no entry is free, or there's too little room.
pub fn add(block: &mut Block, card_blocks: u32) -> Result<Place, MbrError> {
    check(block)?;
    let free = (0..ENTRIES).find(|&index| is_empty(entry(block, index))).ok_or(MbrError::NoFreeEntry)?;
    let used_end = (0..ENTRIES)
        .map(|index| entry(block, index))
        .filter(|bytes| !is_empty(bytes))
        .map(|bytes| u64::from(word(bytes, START_AT)) + u64::from(word(bytes, SIZE_AT)))
        .max()
        .unwrap_or(0);
    let card_end = u64::from(card_blocks);
    let halfway = used_end + card_end.saturating_sub(used_end) / 2;
    let first_block = halfway.next_multiple_of(u64::from(ALIGNMENT_BLOCKS));
    // Room for a header, one table block and a file, the smallest volume.
    if first_block + u64::from(crate::data_start(1)) >= card_end {
        return Err(MbrError::NoRoom);
    }
    // Both fit in 32 bits, as they're below the card's end.
    let place = Place { first_block: first_block as u32, blocks: (card_end - first_block) as u32 };

    let at = TABLE_AT + free * ENTRY_BYTES;
    let new = &mut block[at..at + ENTRY_BYTES];
    new[FIRST_CHS_AT..FIRST_CHS_AT + CHS_PAST_REACH.len()].copy_from_slice(&CHS_PAST_REACH);
    new[TYPE_AT] = TAIGA_TYPE;
    new[LAST_CHS_AT..LAST_CHS_AT + CHS_PAST_REACH.len()].copy_from_slice(&CHS_PAST_REACH);
    new[START_AT..START_AT + WORD].copy_from_slice(&place.first_block.to_le_bytes());
    new[SIZE_AT..SIZE_AT + WORD].copy_from_slice(&place.blocks.to_le_bytes());
    Ok(place)
}

const _: () = assert!(TABLE_AT + ENTRIES * ENTRY_BYTES == SIGNATURE_AT && SIGNATURE_AT + SIGNATURE.len() == BLOCK_BYTES);
