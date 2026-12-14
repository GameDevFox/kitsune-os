//! TaigaFS: Kitsune's own filesystem, tiny like the palmtop tiger it's named for. One level
//! of files, no directories, as "Files" in `docs/vision.md` decides:
//!
//! ```text
//! block 0         header: "TAIGAFS\0", version, how many blocks the volume has, and
//!                 how many blocks its table takes
//! blocks 1 to n   the table: 16 entries of 32 bytes a block, each a name, a first block
//!                 and a length
//! the rest        files, each in one piece, starting on a block
//! ```
//!
//! The table's size is chosen when formatting, as it can't grow once files follow it. A
//! big one costs little: 1,024 entries take 32 KB.
//!
//! Numbers are little-endian. An entry whose name starts with a zero byte is free.
//!
//! **Saving never touches the old version.** The new one is written where no file is, the old
//! one included, and only then is its entry switched, by rewriting the one table block that
//! holds it. A power cut before that leaves the old version, and one after it the new. This
//! counts on a single block write being all or nothing, as SD cards do their best to make
//! it; LittleFS is the prior art for not counting on it.
#![cfg_attr(not(test), no_std)]

pub use fat::{Block, Blocks, BLOCK_BYTES};

pub mod mbr;

pub const MAGIC: [u8; 8] = *b"TAIGAFS\0";
pub const VERSION: u32 = 1;
pub const ENTRY_BYTES: usize = 32;
pub const NAME_BYTES: usize = 24;
pub const ENTRIES_PER_BLOCK: usize = BLOCK_BYTES / ENTRY_BYTES;
/// The most entries a volume here can have, as its whole table is kept in memory, and
/// there's no allocator to size that to the volume.
pub const MAX_ENTRIES: usize = 1024;
const HEADER_BLOCK: u32 = 0;
const TABLE_START: u32 = 1;

/// Where files start on a volume whose table takes `table_blocks`.
pub const fn data_start(table_blocks: u32) -> u32 {
    TABLE_START + table_blocks
}

/// Where each field sits, in the header and in an entry.
const MAGIC_AT: usize = 0;
const VERSION_AT: usize = 8;
const BLOCKS_AT: usize = 12;
const TABLE_BLOCKS_AT: usize = 16;
const START_AT: usize = NAME_BYTES;
const LENGTH_AT: usize = NAME_BYTES + 4;
const WORD: usize = 4;

/// Names are printable ASCII, so any screen and terminal can show them.
const FIRST_NAME_BYTE: u8 = 0x20;
const LAST_NAME_BYTE: u8 = 0x7E;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaigaError {
    /// The device reported an error.
    Device,
    /// Block 0 doesn't start with the magic number, so this isn't TaigaFS.
    NotTaiga,
    /// A version this doesn't know.
    Version(u32),
    /// Too few blocks for the header, the table and a file.
    TooSmall,
    /// A table of no entries, of more than `MAX_ENTRIES`, or not of whole blocks, which
    /// is this many entries.
    TableSize(usize),
    /// An entry reaches outside the volume, or overlaps another.
    Damaged,
    /// A name that's empty, too long, or not printable ASCII.
    Name,
    /// No entry is free for a new file.
    TableFull,
    /// No stretch of free blocks is long enough.
    NoRoom,
    NotFound,
    /// The buffer is shorter than the file, which is this long.
    BufferTooSmall(usize),
}

impl From<fat::DeviceError> for TaigaError {
    fn from(_: fat::DeviceError) -> Self {
        TaigaError::Device
    }
}

/// A file's entry in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    name: [u8; NAME_BYTES],
    pub start: u32,
    pub length: u32,
}

impl Entry {
    const FREE: Entry = Entry { name: [0; NAME_BYTES], start: 0, length: 0 };

    pub fn name(&self) -> &[u8] {
        let end = self.name.iter().position(|&byte| byte == 0).unwrap_or(NAME_BYTES);
        &self.name[..end]
    }

    fn is_free(&self) -> bool {
        self.name[0] == 0
    }

    /// How many blocks it takes.
    pub fn blocks(&self) -> u32 {
        blocks_for(self.length as usize)
    }

    fn end(&self) -> u32 {
        self.start + self.blocks()
    }

    fn read(bytes: &[u8]) -> Self {
        Entry { name: bytes[..NAME_BYTES].try_into().unwrap(), start: word(bytes, START_AT), length: word(bytes, LENGTH_AT) }
    }

    fn write(&self, bytes: &mut [u8]) {
        bytes[..NAME_BYTES].copy_from_slice(&self.name);
        bytes[START_AT..START_AT + WORD].copy_from_slice(&self.start.to_le_bytes());
        bytes[LENGTH_AT..LENGTH_AT + WORD].copy_from_slice(&self.length.to_le_bytes());
    }
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + WORD].try_into().unwrap())
}

fn blocks_for(length: usize) -> u32 {
    length.div_ceil(BLOCK_BYTES) as u32
}

fn check_name(name: &[u8]) -> Result<[u8; NAME_BYTES], TaigaError> {
    let printable = name.iter().all(|byte| (FIRST_NAME_BYTE..=LAST_NAME_BYTE).contains(byte));
    if name.is_empty() || name.len() > NAME_BYTES || !printable {
        return Err(TaigaError::Name);
    }
    let mut padded = [0; NAME_BYTES];
    padded[..name.len()].copy_from_slice(name);
    Ok(padded)
}

/// How many table blocks `entries` take, if it's a table this allows.
fn blocks_for_table(entries: usize) -> Result<u32, TaigaError> {
    let whole = entries > 0 && entries <= MAX_ENTRIES && entries.is_multiple_of(ENTRIES_PER_BLOCK);
    if whole { Ok((entries / ENTRIES_PER_BLOCK) as u32) } else { Err(TaigaError::TableSize(entries)) }
}

/// Writes an empty TaigaFS over the first blocks of `device`, which has `blocks` in all,
/// with room in its table for `entries` files, a multiple of `ENTRIES_PER_BLOCK`.
///
/// # Errors
/// If the table's size isn't allowed, there's no room for a file, or the device fails.
pub fn format<D: Blocks>(device: &mut D, blocks: u32, entries: usize) -> Result<(), TaigaError> {
    let table_blocks = blocks_for_table(entries)?;
    if blocks <= data_start(table_blocks) {
        return Err(TaigaError::TooSmall);
    }
    let empty = [0; BLOCK_BYTES];
    for table_block in 0..table_blocks {
        device.write(TABLE_START + table_block, &empty)?;
    }
    // The header goes last, so a volume cut short while formatting isn't taken for one.
    let mut header = empty;
    header[MAGIC_AT..MAGIC_AT + MAGIC.len()].copy_from_slice(&MAGIC);
    header[VERSION_AT..VERSION_AT + WORD].copy_from_slice(&VERSION.to_le_bytes());
    header[BLOCKS_AT..BLOCKS_AT + WORD].copy_from_slice(&blocks.to_le_bytes());
    header[TABLE_BLOCKS_AT..TABLE_BLOCKS_AT + WORD].copy_from_slice(&table_blocks.to_le_bytes());
    device.write(HEADER_BLOCK, &header)?;
    Ok(())
}

/// A mounted volume: its size and its table, kept in memory, as they're small.
pub struct Volume {
    blocks: u32,
    /// How many of `entries` this volume's table has.
    count: usize,
    entries: [Entry; MAX_ENTRIES],
}

impl Volume {
    /// Reads the header and the table, and checks no entry is out of place.
    ///
    /// # Errors
    /// If it isn't a TaigaFS volume this understands, it's damaged, or the device fails.
    pub fn mount<D: Blocks>(device: &mut D) -> Result<Self, TaigaError> {
        let mut header = [0; BLOCK_BYTES];
        device.read(HEADER_BLOCK, &mut header)?;
        if header[MAGIC_AT..MAGIC_AT + MAGIC.len()] != MAGIC {
            return Err(TaigaError::NotTaiga);
        }
        let version = word(&header, VERSION_AT);
        if version != VERSION {
            return Err(TaigaError::Version(version));
        }
        let blocks = word(&header, BLOCKS_AT);
        let count = (word(&header, TABLE_BLOCKS_AT) as usize).saturating_mul(ENTRIES_PER_BLOCK);
        let table_blocks = blocks_for_table(count)?;
        if blocks <= data_start(table_blocks) {
            return Err(TaigaError::TooSmall);
        }
        let mut entries = [Entry::FREE; MAX_ENTRIES];
        let mut table = [0; BLOCK_BYTES];
        for (table_block, chunk) in entries[..count].chunks_exact_mut(ENTRIES_PER_BLOCK).enumerate() {
            device.read(TABLE_START + table_block as u32, &mut table)?;
            for (entry, bytes) in chunk.iter_mut().zip(table.chunks_exact(ENTRY_BYTES)) {
                *entry = Entry::read(bytes);
            }
        }
        let volume = Volume { blocks, count, entries };
        let used = || volume.entries.iter().filter(|entry| !entry.is_free());
        for (index, entry) in used().enumerate() {
            let outside = entry.start < volume.data_start() || u64::from(entry.start) + u64::from(entry.blocks()) > u64::from(blocks);
            let overlapping = used().skip(index + 1).any(|other| volume.overlaps(entry.start, entry.blocks(), other));
            if outside || overlapping || check_name(entry.name()).is_err() {
                return Err(TaigaError::Damaged);
            }
        }
        Ok(volume)
    }

    /// The files, in table order.
    pub fn files(&self) -> impl Iterator<Item = &Entry> {
        self.table().iter().filter(|entry| !entry.is_free())
    }

    /// How many files the table has room for.
    pub fn capacity(&self) -> usize {
        self.count
    }

    fn table(&self) -> &[Entry] {
        &self.entries[..self.count]
    }

    fn data_start(&self) -> u32 {
        data_start((self.count / ENTRIES_PER_BLOCK) as u32)
    }

    pub fn find(&self, name: &[u8]) -> Option<&Entry> {
        self.files().find(|entry| entry.name() == name)
    }

    /// Reads a file into the start of `into`, returning its length.
    ///
    /// # Errors
    /// If there's no such file, `into` is too short, or the device fails.
    pub fn read<D: Blocks>(&self, device: &mut D, name: &[u8], into: &mut [u8]) -> Result<usize, TaigaError> {
        let entry = *self.find(name).ok_or(TaigaError::NotFound)?;
        let length = entry.length as usize;
        let into = into.get_mut(..length).ok_or(TaigaError::BufferTooSmall(length))?;
        let whole = length / BLOCK_BYTES * BLOCK_BYTES;
        // A card refuses a transfer of no blocks, which a file shorter than one has.
        if whole > 0 {
            device.read_many(entry.start, &mut into[..whole])?;
        }
        if whole < length {
            let mut last = [0; BLOCK_BYTES];
            device.read(entry.start + (whole / BLOCK_BYTES) as u32, &mut last)?;
            into[whole..].copy_from_slice(&last[..length - whole]);
        }
        Ok(length)
    }

    /// Saves `data` as the file `name`, replacing any file of that name only once the new
    /// version is written in full.
    ///
    /// # Errors
    /// If the name isn't allowed, there's no room or no free entry, or the device fails, in
    /// which case any old version is still there.
    pub fn save<D: Blocks>(&mut self, device: &mut D, name: &[u8], data: &[u8]) -> Result<(), TaigaError> {
        let padded = check_name(name)?;
        let index = self.table().iter().position(|entry| !entry.is_free() && entry.name() == name);
        let index = index.or_else(|| self.table().iter().position(Entry::is_free)).ok_or(TaigaError::TableFull)?;
        let length = u32::try_from(data.len()).map_err(|_| TaigaError::NoRoom)?;
        let start = self.free_stretch(blocks_for(data.len())).ok_or(TaigaError::NoRoom)?;

        let whole = data.len() / BLOCK_BYTES * BLOCK_BYTES;
        // A card refuses a transfer of no blocks, which a file shorter than one has.
        if whole > 0 {
            device.write_many(start, &data[..whole])?;
        }
        if whole < data.len() {
            let mut last = [0; BLOCK_BYTES];
            last[..data.len() - whole].copy_from_slice(&data[whole..]);
            device.write(start + (whole / BLOCK_BYTES) as u32, &last)?;
        }
        self.commit(device, index, Entry { name: padded, start, length })
    }

    /// Deletes a file, by freeing its entry.
    ///
    /// # Errors
    /// If there's no such file, or the device fails.
    pub fn delete<D: Blocks>(&mut self, device: &mut D, name: &[u8]) -> Result<(), TaigaError> {
        let index = self.table().iter().position(|entry| !entry.is_free() && entry.name() == name).ok_or(TaigaError::NotFound)?;
        self.commit(device, index, Entry::FREE)
    }

    /// Puts `entry` at `index`, writing the one table block that holds it. The table in
    /// memory only changes once the write has worked.
    fn commit<D: Blocks>(&mut self, device: &mut D, index: usize, entry: Entry) -> Result<(), TaigaError> {
        let table_block = index / ENTRIES_PER_BLOCK;
        let first = table_block * ENTRIES_PER_BLOCK;
        let mut block = [0; BLOCK_BYTES];
        for (offset, bytes) in block.chunks_exact_mut(ENTRY_BYTES).enumerate() {
            let at = first + offset;
            if at == index { entry } else { self.entries[at] }.write(bytes);
        }
        device.write(TABLE_START + table_block as u32, &block)?;
        self.entries[index] = entry;
        Ok(())
    }

    /// The first block of the lowest stretch of `length` blocks that no file uses, the
    /// file being replaced included.
    fn free_stretch(&self, length: u32) -> Option<u32> {
        // A stretch that fits starts at the data's start or just after a file.
        let starts = core::iter::once(self.data_start()).chain(self.files().map(Entry::end));
        starts
            .filter(|&start| u64::from(start) + u64::from(length) <= u64::from(self.blocks))
            .filter(|&start| !self.files().any(|file| self.overlaps(start, length, file)))
            .min()
    }

    fn overlaps(&self, start: u32, length: u32, file: &Entry) -> bool {
        start < file.end() && file.start < start + length
    }
}
