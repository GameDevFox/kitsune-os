use fat::DeviceError;
use taigafs::{data_start, format, Block, Blocks, TaigaError, Volume, BLOCK_BYTES, ENTRIES_PER_BLOCK, MAX_ENTRIES, NAME_BYTES};

const VOLUME_BLOCKS: u32 = 64;
/// The tests' table: four blocks, so files start at block 5.
const ENTRIES: usize = 64;
const DATA_START: u32 = data_start((ENTRIES / ENTRIES_PER_BLOCK) as u32);

/// A volume in memory, which can be made to lose power: every write after `writes_left`
/// runs out fails, and changes nothing.
struct Memory {
    blocks: Vec<Block>,
    writes_left: Option<usize>,
    writes: usize,
}

impl Memory {
    fn new(blocks: u32) -> Self {
        Self { blocks: vec![[0; BLOCK_BYTES]; blocks as usize], writes_left: None, writes: 0 }
    }

    fn formatted() -> Self {
        let mut memory = Self::new(VOLUME_BLOCKS);
        format(&mut memory, VOLUME_BLOCKS, ENTRIES).unwrap();
        memory
    }
}

impl Blocks for Memory {
    /// An SD card refuses a transfer of no blocks, so this does too.
    fn write_many(&mut self, first: u32, data: &[u8]) -> Result<(), DeviceError> {
        if data.is_empty() {
            return Err(DeviceError);
        }
        for (index, block) in data.chunks_exact(BLOCK_BYTES).enumerate() {
            self.write(first + index as u32, block.try_into().unwrap())?;
        }
        Ok(())
    }

    fn read_many(&mut self, first: u32, data: &mut [u8]) -> Result<(), DeviceError> {
        if data.is_empty() {
            return Err(DeviceError);
        }
        for (index, block) in data.chunks_exact_mut(BLOCK_BYTES).enumerate() {
            self.read(first + index as u32, block.try_into().unwrap())?;
        }
        Ok(())
    }

    fn read(&mut self, block: u32, data: &mut Block) -> Result<(), DeviceError> {
        *data = *self.blocks.get(block as usize).ok_or(DeviceError)?;
        Ok(())
    }

    fn write(&mut self, block: u32, data: &Block) -> Result<(), DeviceError> {
        if let Some(left) = self.writes_left.as_mut() {
            if *left == 0 {
                return Err(DeviceError);
            }
            *left -= 1;
        }
        self.writes += 1;
        *self.blocks.get_mut(block as usize).ok_or(DeviceError)? = *data;
        Ok(())
    }
}

/// A file's contents, read through a freshly mounted volume, as after a reboot.
fn contents(memory: &mut Memory, name: &[u8]) -> Result<Vec<u8>, TaigaError> {
    let volume = Volume::mount(memory)?;
    let mut buffer = vec![0; VOLUME_BLOCKS as usize * BLOCK_BYTES];
    let length = volume.read(memory, name, &mut buffer)?;
    buffer.truncate(length);
    Ok(buffer)
}

/// Bytes that differ from block to block, so a block read from the wrong place shows.
fn pattern(length: usize, seed: u8) -> Vec<u8> {
    (0..length).map(|index| (index as u8).wrapping_mul(31).wrapping_add(seed)).collect()
}

#[test]
fn a_saved_file_reads_back_after_mounting_again() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    // Less than a block, a whole block, and a block and a bit.
    for (name, length) in [(&b"short"[..], 5), (b"exact", BLOCK_BYTES), (b"longer", BLOCK_BYTES + 7), (b"empty", 0)] {
        volume.save(&mut memory, name, &pattern(length, length as u8)).unwrap();
    }
    for (name, length) in [(&b"short"[..], 5), (b"exact", BLOCK_BYTES), (b"longer", BLOCK_BYTES + 7), (b"empty", 0)] {
        assert_eq!(contents(&mut memory, name).unwrap(), pattern(length, length as u8));
    }
    let volume = Volume::mount(&mut memory).unwrap();
    let names: Vec<&[u8]> = volume.files().map(|entry| entry.name()).collect();
    assert_eq!(names, [&b"short"[..], b"exact", b"longer", b"empty"]);
}

#[test]
fn saving_again_replaces_the_file_and_leaves_others_alone() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    volume.save(&mut memory, b"a", &pattern(700, 1)).unwrap();
    volume.save(&mut memory, b"b", &pattern(900, 2)).unwrap();
    // Longer than before, so it can't go where it was.
    volume.save(&mut memory, b"a", &pattern(3000, 3)).unwrap();
    assert_eq!(contents(&mut memory, b"a").unwrap(), pattern(3000, 3));
    assert_eq!(contents(&mut memory, b"b").unwrap(), pattern(900, 2));
    assert_eq!(Volume::mount(&mut memory).unwrap().files().count(), 2);
}

#[test]
fn a_new_version_never_goes_over_the_old_one() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    volume.save(&mut memory, b"a", &pattern(100, 1)).unwrap();
    let old = *volume.find(b"a").unwrap();
    volume.save(&mut memory, b"a", &pattern(100, 2)).unwrap();
    let new = *volume.find(b"a").unwrap();
    assert!(new.start >= old.start + old.blocks(), "{old:?} then {new:?}");
    // The old version's room is free again, so a third save goes back there.
    volume.save(&mut memory, b"a", &pattern(100, 3)).unwrap();
    assert_eq!(volume.find(b"a").unwrap().start, old.start);
}

#[test]
fn a_power_cut_at_any_point_of_a_save_leaves_one_version_or_the_other_whole() {
    let old = pattern(1500, 1);
    let new = pattern(2100, 2);
    let mut probe = Memory::formatted();
    Volume::mount(&mut probe).unwrap().save(&mut probe, b"file", &old).unwrap();
    let before = probe.writes;
    Volume::mount(&mut probe).unwrap().save(&mut probe, b"file", &new).unwrap();
    let writes = probe.writes - before;

    for cut_after in 0..=writes {
        let mut memory = Memory::formatted();
        let mut volume = Volume::mount(&mut memory).unwrap();
        volume.save(&mut memory, b"file", &old).unwrap();
        memory.writes_left = Some(cut_after);
        let saved = volume.save(&mut memory, b"file", &new);
        memory.writes_left = None;
        let expected = if cut_after == writes { &new } else { &old };
        assert_eq!(saved.is_ok(), cut_after == writes, "cut after {cut_after} of {writes} writes");
        assert_eq!(&contents(&mut memory, b"file").unwrap(), expected, "cut after {cut_after} of {writes} writes");
    }
}

#[test]
fn a_failed_save_leaves_the_table_in_memory_as_it_was() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    volume.save(&mut memory, b"a", &pattern(10, 1)).unwrap();
    memory.writes_left = Some(1);
    assert_eq!(volume.save(&mut memory, b"a", &pattern(10, 2)), Err(TaigaError::Device));
    memory.writes_left = None;
    let mut buffer = [0; 10];
    volume.read(&mut memory, b"a", &mut buffer).unwrap();
    assert_eq!(buffer.to_vec(), pattern(10, 1));
}

#[test]
fn deleting_frees_the_name_and_the_room() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    volume.save(&mut memory, b"a", &pattern(1000, 1)).unwrap();
    let start = volume.find(b"a").unwrap().start;
    volume.delete(&mut memory, b"a").unwrap();
    assert_eq!(contents(&mut memory, b"a"), Err(TaigaError::NotFound));
    assert_eq!(volume.delete(&mut memory, b"a"), Err(TaigaError::NotFound));
    volume.save(&mut memory, b"b", &pattern(1000, 2)).unwrap();
    assert_eq!(volume.find(b"b").unwrap().start, start);
}

#[test]
fn a_file_too_big_for_any_free_stretch_is_refused() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    let room = (VOLUME_BLOCKS - DATA_START) as usize * BLOCK_BYTES;
    volume.save(&mut memory, b"all", &pattern(room, 1)).unwrap();
    assert_eq!(volume.save(&mut memory, b"more", &[1]), Err(TaigaError::NoRoom));
    // Replacing it needs room for both at once.
    assert_eq!(volume.save(&mut memory, b"all", &[1]), Err(TaigaError::NoRoom));
    volume.save(&mut memory, b"none", &[]).unwrap();
}

#[test]
fn a_full_table_is_refused() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    for number in 0..ENTRIES {
        volume.save(&mut memory, format!("{number}").as_bytes(), &[]).unwrap();
    }
    assert_eq!(volume.save(&mut memory, b"one more", &[]), Err(TaigaError::TableFull));
    // Replacing one still works, as it reuses its entry.
    volume.save(&mut memory, b"7", &[7]).unwrap();
}

#[test]
fn names_must_be_short_printable_and_not_empty() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    let longest = vec![b'x'; NAME_BYTES];
    volume.save(&mut memory, &longest, &[1]).unwrap();
    assert_eq!(contents(&mut memory, &longest).unwrap(), [1]);
    for bad in [&b""[..], &[b'x'; NAME_BYTES + 1], b"tab\there", b"nul\0", "café".as_bytes()] {
        assert_eq!(volume.save(&mut memory, bad, &[1]), Err(TaigaError::Name), "{bad:?}");
    }
}

#[test]
fn reading_needs_room_for_the_whole_file() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    volume.save(&mut memory, b"a", &pattern(600, 1)).unwrap();
    let mut short = [0; 599];
    assert_eq!(volume.read(&mut memory, b"a", &mut short), Err(TaigaError::BufferTooSmall(600)));
}

#[test]
fn only_a_volume_this_understands_mounts() {
    let mut blank = Memory::new(VOLUME_BLOCKS);
    assert!(matches!(Volume::mount(&mut blank), Err(TaigaError::NotTaiga)));
    assert_eq!(format(&mut blank, DATA_START, ENTRIES), Err(TaigaError::TooSmall));

    let mut memory = Memory::formatted();
    memory.blocks[0][8] = 2;
    assert!(matches!(Volume::mount(&mut memory), Err(TaigaError::Version(2))));
}

#[test]
fn a_table_with_overlapping_or_outside_entries_is_damaged() {
    let mut memory = Memory::formatted();
    let mut volume = Volume::mount(&mut memory).unwrap();
    volume.save(&mut memory, b"a", &pattern(1000, 1)).unwrap();
    volume.save(&mut memory, b"b", &pattern(1000, 2)).unwrap();
    // The table starts at block 1, and each entry's first block is at byte 24.
    let second_start = 32 + NAME_BYTES;
    let first = memory.blocks[1][NAME_BYTES..NAME_BYTES + 4].to_vec();
    memory.blocks[1][second_start..second_start + 4].copy_from_slice(&first);
    assert!(matches!(Volume::mount(&mut memory), Err(TaigaError::Damaged)));
    memory.blocks[1][second_start..second_start + 4].copy_from_slice(&(VOLUME_BLOCKS - 1).to_le_bytes());
    assert!(matches!(Volume::mount(&mut memory), Err(TaigaError::Damaged)));
    // Inside the table, where no file may be, though clear of the other file.
    memory.blocks[1][second_start..second_start + 4].copy_from_slice(&2u32.to_le_bytes());
    assert!(matches!(Volume::mount(&mut memory), Err(TaigaError::Damaged)));
}

#[test]
fn a_format_cut_short_isnt_taken_for_a_volume() {
    for cut_after in 0..5 {
        let mut memory = Memory::new(VOLUME_BLOCKS);
        memory.writes_left = Some(cut_after);
        assert!(format(&mut memory, VOLUME_BLOCKS, ENTRIES).is_err());
        memory.writes_left = None;
        assert!(matches!(Volume::mount(&mut memory), Err(TaigaError::NotTaiga)), "cut after {cut_after}");
    }
}

#[test]
fn the_table_is_as_big_as_formatting_asked() {
    let mut memory = Memory::new(VOLUME_BLOCKS);
    format(&mut memory, VOLUME_BLOCKS, 2 * ENTRIES_PER_BLOCK).unwrap();
    let mut volume = Volume::mount(&mut memory).unwrap();
    assert_eq!(volume.capacity(), 2 * ENTRIES_PER_BLOCK);
    volume.save(&mut memory, b"first", &[1]).unwrap();
    // After the header and two table blocks.
    assert_eq!(volume.find(b"first").unwrap().start, 3);
    for number in 1..2 * ENTRIES_PER_BLOCK {
        volume.save(&mut memory, format!("{number}").as_bytes(), &[]).unwrap();
    }
    assert_eq!(volume.save(&mut memory, b"one more", &[]), Err(TaigaError::TableFull));
    // Mounting again reads the same size from the header.
    assert_eq!(Volume::mount(&mut memory).unwrap().files().count(), 2 * ENTRIES_PER_BLOCK);
}

#[test]
fn the_biggest_table_works_and_bigger_ones_are_refused() {
    let table_blocks = (MAX_ENTRIES / ENTRIES_PER_BLOCK) as u32;
    let blocks = data_start(table_blocks) + 1;
    let mut memory = Memory::new(blocks);
    format(&mut memory, blocks, MAX_ENTRIES).unwrap();
    let mut volume = Volume::mount(&mut memory).unwrap();
    assert_eq!(volume.capacity(), MAX_ENTRIES);
    volume.save(&mut memory, b"last block", &[9]).unwrap();
    assert_eq!(volume.find(b"last block").unwrap().start, blocks - 1);
    assert_eq!(contents(&mut memory, b"last block").unwrap(), [9]);

    for entries in [0, ENTRIES_PER_BLOCK + 1, MAX_ENTRIES + ENTRIES_PER_BLOCK] {
        assert_eq!(format(&mut Memory::new(VOLUME_BLOCKS), VOLUME_BLOCKS, entries), Err(TaigaError::TableSize(entries)));
    }
}

#[test]
fn a_header_with_a_table_size_out_of_range_doesnt_mount() {
    // The header keeps the table's size in blocks at byte 16.
    for table_blocks in [0u32, (MAX_ENTRIES / ENTRIES_PER_BLOCK) as u32 + 1] {
        let mut memory = Memory::formatted();
        memory.blocks[0][16..20].copy_from_slice(&table_blocks.to_le_bytes());
        let entries = table_blocks as usize * ENTRIES_PER_BLOCK;
        assert!(matches!(Volume::mount(&mut memory), Err(TaigaError::TableSize(found)) if found == entries), "{table_blocks} blocks");
    }
}
