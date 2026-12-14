//! What's on the SD card, read through whatever the board offers.

use fat::{Block, Blocks, DeviceError, FatError, Volume};
use taigafs::mbr::{self, MbrError, Place};

use crate::board::{read_blocks, write_blocks, BLOCK_BYTES};

const PARTITION_START_AT: usize = 446 + 8;
const PARTITION_SIZE_AT: usize = 446 + 12;
const SIGNATURE_AT: usize = 510;
const SIGNATURE: [u8; 2] = [0x55, 0xAA];
const FAT32_VOLUME_ID_AT: usize = 0x43;
const WORD_BYTES: usize = 4;

/// Where images sit on the card: 5 GiB in, which a survey found blank. The space after
/// the first partition isn't, as it holds old data from the card's previous use.
/// See "What else is on the card" in `docs/hardware-notes.md`.
const IMAGE_AREA_BLOCK: u32 = 10 * 1024 * 1024;

fn word_at(block: &[u8; BLOCK_BYTES], at: usize) -> u32 {
    let mut bytes = [0; WORD_BYTES];
    bytes.copy_from_slice(&block[at..at + WORD_BYTES]);
    u32::from_le_bytes(bytes)
}

/// How much the image area holds: as much as the image region in RAM.
const IMAGE_AREA_BYTES: usize = 12 * 1024 * 1024;
/// Where the images' table keeps its count and entries, as `assets.rs` reads them, and the
/// blocks it can take, at most 128 entries.
const TABLE_COUNT_AT: usize = 8;
const TABLE_AT: usize = 12;
const TABLE_ENTRY_BYTES: usize = 8;
const MAX_TABLE_ENTRIES: usize = 128;
const TABLE_BLOCKS: usize = (TABLE_AT + MAX_TABLE_ENTRIES * TABLE_ENTRY_BYTES).div_ceil(BLOCK_BYTES);
/// What the image region's table starts with, in every version of its format.
const IMAGES_MAGIC: &[u8] = b"KITSASS";
/// Blocks read with one command: 1 MB.
const IMAGE_READ_BLOCKS: usize = 2048;

/// How far the images in the area reach, by their table, rounded up to whole blocks: 0 if
/// it's blank, or `None` if it holds something else or can't be read.
fn images_end(area: u32) -> Option<usize> {
    let mut head = [0; TABLE_BLOCKS * BLOCK_BYTES];
    read_blocks(area, &mut head).ok()?;
    if head[..BLOCK_BYTES].iter().all(|byte| *byte == 0) {
        return Some(0);
    }
    let count = word_at(head[..BLOCK_BYTES].try_into().unwrap(), TABLE_COUNT_AT) as usize;
    if !head.starts_with(IMAGES_MAGIC) || count > MAX_TABLE_ENTRIES {
        return None;
    }
    let entry = |index: usize, field: usize| {
        let at = TABLE_AT + index * TABLE_ENTRY_BYTES + field;
        u32::from_le_bytes(head[at..at + WORD_BYTES].try_into().unwrap()) as usize
    };
    let end = (0..count).map(|index| entry(index, 0).saturating_add(entry(index, WORD_BYTES))).max().unwrap_or(0);
    (end <= IMAGE_AREA_BYTES).then(|| end.next_multiple_of(BLOCK_BYTES))
}

/// Reads the images in the raw area into the start of `into`, returning their length,
/// rounded up to whole blocks, or `None` if the area is blank, holds something else, or
/// can't be read, or they don't fit.
pub fn read_raw_images(into: &mut [u8]) -> Option<usize> {
    let area = image_area()?;
    let end = images_end(area)?;
    let into = into.get_mut(..end).filter(|_| end > 0)?;
    for (index, piece) in into.chunks_mut(IMAGE_READ_BLOCKS * BLOCK_BYTES).enumerate() {
        read_blocks(area + (index * IMAGE_READ_BLOCKS) as u32, piece).ok()?;
    }
    Some(end)
}

/// Where images start on the card. Returns `None` if the card can't be read, has no
/// partition table, or its first partition reaches that far.
pub fn image_area() -> Option<u32> {
    let mut block = [0; BLOCK_BYTES];
    read_blocks(0, &mut block).ok()?;
    if block[SIGNATURE_AT..SIGNATURE_AT + SIGNATURE.len()] != SIGNATURE {
        return None;
    }
    let partition_end = word_at(&block, PARTITION_START_AT).checked_add(word_at(&block, PARTITION_SIZE_AT))?;
    (partition_end <= IMAGE_AREA_BLOCK).then_some(IMAGE_AREA_BLOCK)
}

/// Above any card's size: SDXC cards address blocks with 32 bits.
const MOST_BLOCKS: u64 = 1 << 32;

/// How many blocks the card has, found by reading: a read past its end fails, as the card
/// answers with an out-of-range error and sends nothing. A binary search, so about 32
/// reads. The driver doesn't ask the card for its size, which would mean taking it out
/// of the state the firmware left it in. Each read past the end waits out the driver's
/// timeout, so this took 18 s on the Pi's card, and is only for adding a partition.
/// Returns `None` if block 0 can't be read.
fn size() -> Option<u32> {
    let mut block = [0; BLOCK_BYTES];
    let readable = |number: u64, block: &mut [u8; BLOCK_BYTES]| read_blocks(number as u32, block).is_ok();
    if !readable(0, &mut block) {
        return None;
    }
    // Block `low` reads and `high` doesn't, or is past what can be addressed.
    let (mut low, mut high) = (0, MOST_BLOCKS);
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if readable(middle, &mut block) {
            low = middle;
        } else {
            high = middle;
        }
    }
    u32::try_from(high).ok()
}

/// Why TaigaFS's partition couldn't be found or added.
#[derive(Debug)]
pub enum PartitionError {
    /// Block 0 couldn't be read or written.
    Card,
    // Only ever printed, which the compiler doesn't count as reading it.
    #[allow(dead_code)]
    Table(MbrError),
    /// Reading the card's size failed.
    NoSize,
    /// Block 0 read back differently from what was written.
    Mismatch,
}

/// TaigaFS's partition: from the MBR, or, if it has none, added to it, in the second half of
/// the space after the boot partition, and read back to check. Adding writes only the free
/// entry it goes in, and prints the table as it was first, so it can be put back by hand.
pub fn taiga_partition() -> Result<Place, PartitionError> {
    let mut block = [0; BLOCK_BYTES];
    read_blocks(0, &mut block).map_err(|_| PartitionError::Card)?;
    if let Some(place) = mbr::find(&block).map_err(PartitionError::Table)? {
        return Ok(place);
    }
    println!("TaigaFS: no partition yet, so finding the card's size to add one, which takes a while.");
    let card_blocks = size().ok_or(PartitionError::NoSize)?;
    print!("TaigaFS: the partition table before, bytes 446 to 511 of block 0:");
    for byte in &block[mbr::TABLE_AT..] {
        print!(" {byte:02x}");
    }
    println!();
    let place = mbr::add(&mut block, card_blocks).map_err(PartitionError::Table)?;
    write_blocks(0, &block).map_err(|_| PartitionError::Card)?;
    let mut read_back = [0; BLOCK_BYTES];
    read_blocks(0, &mut read_back).map_err(|_| PartitionError::Card)?;
    if read_back != block {
        return Err(PartitionError::Mismatch);
    }
    println!("TaigaFS: added its partition to the table, {} blocks from block {}, on a card of {card_blocks}.", place.blocks, place.first_block);
    Ok(place)
}

/// The kernels the firmware can boot, which are worth reporting.
const KERNEL_FILES: [&str; 2] = ["kitsune-next.img", "kitsune.img"];

/// The only files the kernel may ever change. The old kernel isn't one of them.
const WRITABLE_FILES: [&str; 3] = ["kitsune-next.img", "kitsune-try.img", "update-test.bin"];

/// A partition, addressed from its own start, which keeps writes and long reads inside it.
pub struct Partition {
    first_block: u32,
    /// How many blocks it has.
    blocks: u32,
}

impl Blocks for Partition {
    fn read(&mut self, block: u32, data: &mut Block) -> Result<(), DeviceError> {
        read_blocks(self.first_block + block, data).map_err(|_| DeviceError)
    }

    fn write(&mut self, block: u32, data: &Block) -> Result<(), DeviceError> {
        self.write_many(block, data)
    }

    fn write_many(&mut self, first: u32, data: &[u8]) -> Result<(), DeviceError> {
        self.check(first, data.len())?;
        write_blocks(self.first_block + first, data).map_err(|_| DeviceError)
    }

    fn read_many(&mut self, first: u32, data: &mut [u8]) -> Result<(), DeviceError> {
        self.check(first, data.len())?;
        read_blocks(self.first_block + first, data).map_err(|_| DeviceError)
    }
}

impl Partition {
    pub fn new(first_block: u32, blocks: u32) -> Self {
        Self { first_block, blocks }
    }

    /// The card's block number of one of the partition's.
    pub fn card_block(&self, block: u32) -> u32 {
        self.first_block + block
    }

    /// Refuses `bytes` from block `first` unless every block of them is inside the partition.
    fn check(&self, first: u32, bytes: usize) -> Result<(), DeviceError> {
        let end = u32::try_from(bytes.div_ceil(BLOCK_BYTES)).ok().and_then(|count| first.checked_add(count));
        if end.is_some_and(|end| end <= self.blocks) {
            Ok(())
        } else {
            Err(DeviceError)
        }
    }
}

/// Prints where the kernels are, through the filesystem, which shows that it's understood.
fn report_files(first_block: u32) {
    let mut partition = Partition { first_block, blocks: 0 };
    let volume = match Volume::open(&mut partition) {
        Ok(volume) => volume,
        Err(error) => {
            println!("SD card: couldn't read the filesystem: {error:?}");
            return;
        }
    };
    for name in KERNEL_FILES {
        match volume.find(&mut partition, name) {
            Ok(file) => println!("SD card: {name} is {} bytes, from cluster {}.", file.size, file.first_cluster),
            Err(error) => println!("SD card: {name}: {error:?}"),
        }
    }
}

/// Why a file couldn't be overwritten.
#[derive(Debug)]
pub enum OverwriteError {
    /// It's not a file the kernel may change, so nothing was touched.
    NotAllowed,
    /// The card's partition table couldn't be read, so nothing was touched.
    NoPartition,
    // Only ever printed, which the compiler doesn't count as reading it.
    #[allow(dead_code)]
    Fat(FatError),
}

/// Replaces a file's contents in place, with zeros filling the rest of its size, and reads
/// it back to check. The file must be one of `WRITABLE_FILES`.
pub fn overwrite(name: &str, contents: &[u8]) -> Result<(), OverwriteError> {
    if !WRITABLE_FILES.contains(&name) {
        return Err(OverwriteError::NotAllowed);
    }
    let mut block = [0; BLOCK_BYTES];
    read_blocks(0, &mut block).map_err(|_| OverwriteError::NoPartition)?;
    if block[SIGNATURE_AT..SIGNATURE_AT + SIGNATURE.len()] != SIGNATURE {
        return Err(OverwriteError::NoPartition);
    }
    let mut partition = Partition { first_block: word_at(&block, PARTITION_START_AT), blocks: word_at(&block, PARTITION_SIZE_AT) };
    let volume = Volume::open(&mut partition).map_err(OverwriteError::Fat)?;
    let file = volume.find(&mut partition, name).map_err(OverwriteError::Fat)?;
    volume.overwrite(&mut partition, &file, contents).map_err(OverwriteError::Fat)
}

/// Prints the first partition's FAT32 volume ID, which shows that reading works.
pub fn report() {
    let mut block = [0; BLOCK_BYTES];
    if let Err(error) = read_blocks(0, &mut block) {
        println!("Couldn't read the SD card: {error}");
        return;
    }
    if block[SIGNATURE_AT..SIGNATURE_AT + SIGNATURE.len()] != SIGNATURE {
        println!("The SD card has no partition table.");
        return;
    }
    let partition = word_at(&block, PARTITION_START_AT);
    if let Err(error) = read_blocks(partition, &mut block) {
        println!("Couldn't read block {partition} of the SD card: {error}");
        return;
    }
    let id = word_at(&block, FAT32_VOLUME_ID_AT);
    println!("SD card: partition at block {partition}, volume ID {:04X}-{:04X}.", id >> 16, id & 0xFFFF);
    report_files(partition);
}
