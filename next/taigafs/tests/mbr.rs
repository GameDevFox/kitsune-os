use taigafs::mbr::{add, find, MbrError, Place, ALIGNMENT_BLOCKS, TAIGA_TYPE};
use taigafs::{Block, BLOCK_BYTES};

/// The Pi's card as it is: a 32 GB card with a 256 MiB FAT32 partition at block 8192.
const CARD_BLOCKS: u32 = 62_521_344;
const BOOT_START: u32 = 8192;
const BOOT_BLOCKS: u32 = 524_288;
const FAT32_LBA: u8 = 0x0C;

fn mbr_with(partitions: &[(u8, u32, u32)]) -> Block {
    let mut block = [0; BLOCK_BYTES];
    // Boot code, which must be left alone.
    for (index, byte) in block[..446].iter_mut().enumerate() {
        *byte = index as u8;
    }
    for (index, &(kind, start, size)) in partitions.iter().enumerate() {
        let at = 446 + index * 16;
        block[at + 4] = kind;
        block[at + 8..at + 12].copy_from_slice(&start.to_le_bytes());
        block[at + 12..at + 16].copy_from_slice(&size.to_le_bytes());
    }
    block[510] = 0x55;
    block[511] = 0xAA;
    block
}

#[test]
fn it_goes_in_the_second_half_after_the_boot_partition_on_a_boundary() {
    let mut block = mbr_with(&[(FAT32_LBA, BOOT_START, BOOT_BLOCKS)]);
    let before = block;
    let place = add(&mut block, CARD_BLOCKS).unwrap();
    // Halfway from 532480 to the end is 31526912, rounded up to 31531008.
    assert_eq!(place, Place { first_block: 31_531_008, blocks: CARD_BLOCKS - 31_531_008 });
    assert_eq!(place.first_block % ALIGNMENT_BLOCKS, 0);
    // Only the second entry changed.
    assert_eq!(block[..462], before[..462]);
    assert_eq!(block[478..], before[478..]);
    assert_eq!(block[462..478], [0, 0xFE, 0xFF, 0xFF, TAIGA_TYPE, 0xFE, 0xFF, 0xFF, 0x00, 0x20, 0xE1, 0x01, 0x00, 0xE0, 0xD8, 0x01]);
    assert_eq!(find(&block), Ok(Some(place)));
}

#[test]
fn an_existing_partition_is_found_and_none_is_none() {
    let block = mbr_with(&[(FAT32_LBA, BOOT_START, BOOT_BLOCKS), (TAIGA_TYPE, 40_000_000, 1_000_000)]);
    assert_eq!(find(&block), Ok(Some(Place { first_block: 40_000_000, blocks: 1_000_000 })));
    assert_eq!(find(&mbr_with(&[(FAT32_LBA, BOOT_START, BOOT_BLOCKS)])), Ok(None));
}

#[test]
fn it_goes_after_every_partition_there_whichever_entry_is_free() {
    let mut block = mbr_with(&[(0, 0, 0), (FAT32_LBA, BOOT_START, BOOT_BLOCKS), (0x83, 1_000_000, 9_000_000)]);
    let place = add(&mut block, CARD_BLOCKS).unwrap();
    // Halfway from the end of the last, 10000000, to the card's end, rounded up.
    assert_eq!(place.first_block, 36_265_984);
    // The first entry was the free one.
    assert_eq!(block[446 + 4], TAIGA_TYPE);
}

#[test]
fn a_full_table_a_full_card_and_no_table_are_refused_unchanged() {
    let mut full = mbr_with(&[(FAT32_LBA, 1, 1), (FAT32_LBA, 2, 1), (FAT32_LBA, 3, 1), (FAT32_LBA, 4, 1)]);
    let before = full;
    assert_eq!(add(&mut full, CARD_BLOCKS), Err(MbrError::NoFreeEntry));
    assert_eq!(full, before);

    let mut crowded = mbr_with(&[(FAT32_LBA, BOOT_START, CARD_BLOCKS - BOOT_START - 100)]);
    let before = crowded;
    assert_eq!(add(&mut crowded, CARD_BLOCKS), Err(MbrError::NoRoom));
    assert_eq!(crowded, before);

    let mut blank = [0; BLOCK_BYTES];
    assert_eq!(add(&mut blank, CARD_BLOCKS), Err(MbrError::NoTable));
    assert_eq!(find(&blank), Err(MbrError::NoTable));
}
