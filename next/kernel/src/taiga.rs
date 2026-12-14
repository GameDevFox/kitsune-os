//! TaigaFS on the card, through the `taigafs` crate: its partition is found in the MBR, or
//! added there the first time, then mounted at boot. A volume with no TaigaFS header yet is
//! formatted, and one that's damaged or of another version is left alone. The images move
//! in from the card's raw area the first time, as the file `images`, and are read from it
//! after that. See "Files" in `docs/vision.md`.

use core::cell::UnsafeCell;

use taigafs::{format, Blocks, TaigaError, Volume, BLOCK_BYTES};

use crate::board::{self, microseconds};
use crate::card::{self, Partition};

/// The images, the whole region `scripts/make-assets.py` writes, table and all.
pub const IMAGES: &[u8] = b"images";
/// Room for this many files, the most `taigafs` allows, in a 32 KB table.
const ENTRIES: usize = taigafs::MAX_ENTRIES;
/// Blocks read back at a time, into a buffer on the stack, to check a save: 64 KB.
const CHECK_BLOCKS: usize = 128;
const MICROSECONDS_PER_MILLISECOND: u32 = 1000;
const KILOBYTE: u32 = 1024;

struct Mounted {
    partition: Partition,
    volume: Volume,
}

struct Shared(UnsafeCell<Option<Mounted>>);

// SAFETY: the kernel runs on one core with interrupts masked, so nothing can use this at
// the same time. That must change if either of those does.
unsafe impl Sync for Shared {}

static MOUNTED: Shared = Shared(UnsafeCell::new(None));

fn mounted() -> Option<&'static mut Mounted> {
    // SAFETY: see `Shared`, and no caller keeps this across another call to it.
    unsafe { (*MOUNTED.0.get()).as_mut() }
}

/// Finds or adds the partition, mounts it, formatting it if it was never TaigaFS, then moves
/// the images in if they aren't there yet. Prints what it found, and what went wrong.
pub fn start() {
    let place = match card::taiga_partition() {
        Ok(place) => place,
        Err(error) => {
            println!("TaigaFS: no partition, so no files: {error:?}");
            return;
        }
    };
    let mut partition = Partition::new(place.first_block, place.blocks);
    let volume = match Volume::mount(&mut partition) {
        Err(TaigaError::NotTaiga) => {
            println!("TaigaFS: the partition isn't TaigaFS yet, so formatting it.");
            format(&mut partition, place.blocks, ENTRIES).and_then(|()| Volume::mount(&mut partition))
        }
        mounted => mounted,
    };
    let volume = match volume {
        Ok(volume) => volume,
        Err(error) => {
            println!("TaigaFS: couldn't mount the partition at block {}, so left it alone: {error:?}", place.first_block);
            return;
        }
    };
    // SAFETY: see `Shared`; this is the only writer, once at boot.
    unsafe { *MOUNTED.0.get() = Some(Mounted { partition, volume }) };
    if let Some(mounted) = mounted() {
        if mounted.volume.find(IMAGES).is_none() {
            move_images_in();
        }
    }
    report(place.first_block, place.blocks);
}

fn report(first_block: u32, blocks: u32) {
    let Some(mounted) = mounted() else { return };
    let count = mounted.volume.files().count();
    let capacity = mounted.volume.capacity();
    print!("TaigaFS: {} MB from block {first_block}, {count} of {capacity} file(s):", u64::from(blocks) * BLOCK_BYTES as u64 / (u64::from(KILOBYTE) * u64::from(KILOBYTE)));
    for entry in mounted.volume.files() {
        print!(" {} ({} KB)", core::str::from_utf8(entry.name()).unwrap_or("?"), entry.length / KILOBYTE);
    }
    println!(".");
}

/// Copies the images from the card's raw area into the file `images`, through upload
/// memory, which nothing uses at boot.
fn move_images_in() {
    let memory = board::upload_memory();
    let Some(length) = card::read_raw_images(memory) else { return };
    let started = microseconds();
    match save(IMAGES, &memory[..length]) {
        Ok(()) => {
            let elapsed = microseconds().wrapping_sub(started) / MICROSECONDS_PER_MILLISECOND;
            println!("TaigaFS: moved the images in from the card's raw area, {} KB in {elapsed} ms, checked.", length as u32 / KILOBYTE);
        }
        Err(error) => println!("TaigaFS: couldn't move the images in: {error:?}"),
    }
}

/// Why a file couldn't be saved.
#[derive(Debug)]
pub enum SaveError {
    NotMounted,
    // Only ever printed, which the compiler doesn't count as reading it.
    #[allow(dead_code)]
    Taiga(TaigaError),
    /// What was read back differs from what was saved, though its entry already points at it.
    Mismatch,
}

/// Saves `data` as the file `name`, then reads it back to check.
pub fn save(name: &[u8], data: &[u8]) -> Result<(), SaveError> {
    let mounted = mounted().ok_or(SaveError::NotMounted)?;
    mounted.volume.save(&mut mounted.partition, name, data).map_err(SaveError::Taiga)?;
    let entry = *mounted.volume.find(name).ok_or(SaveError::Mismatch)?;
    let mut read_back = [0; CHECK_BLOCKS * BLOCK_BYTES];
    for (index, piece) in data.chunks(read_back.len()).enumerate() {
        let read_back = &mut read_back[..piece.len().next_multiple_of(BLOCK_BYTES)];
        let first = entry.start + (index * CHECK_BLOCKS) as u32;
        mounted.partition.read_many(first, read_back).map_err(|_| SaveError::Taiga(TaigaError::Device))?;
        if &read_back[..piece.len()] != piece {
            return Err(SaveError::Mismatch);
        }
    }
    Ok(())
}

/// The card's block where a file starts, for reading it in place, as the images are.
pub fn card_block(name: &[u8]) -> Option<u32> {
    let mounted = mounted()?;
    let entry = mounted.volume.find(name)?;
    Some(mounted.partition.card_block(entry.start))
}

/// A file's place: the card's block it starts at, and its length in bytes.
#[derive(Clone, Copy)]
pub struct Found {
    pub card_block: u32,
    pub length: usize,
}

pub fn find(name: &[u8]) -> Option<Found> {
    let mounted = mounted()?;
    let entry = mounted.volume.find(name)?;
    Some(Found { card_block: mounted.partition.card_block(entry.start), length: entry.length as usize })
}

/// The longest line `listing` writes: a name, a tab, a length in decimal, and a newline.
const DECIMAL_DIGITS: usize = 10;
pub const LISTING_BYTES: usize = taigafs::MAX_ENTRIES * (taigafs::NAME_BYTES + DECIMAL_DIGITS + 2);

/// Writes the files into the start of `out`, a line each, the name, a tab and the length in
/// bytes, in table order, returning how many bytes that took. Nothing if not mounted.
pub fn listing(out: &mut [u8; LISTING_BYTES]) -> usize {
    let Some(mounted) = mounted() else { return 0 };
    let mut length = 0;
    for entry in mounted.volume.files() {
        let mut digits = [0; DECIMAL_DIGITS];
        let mut start = DECIMAL_DIGITS;
        let mut value = entry.length;
        loop {
            start -= 1;
            digits[start] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        for piece in [entry.name(), b"\t", &digits[start..], b"\n"] {
            out[length..length + piece.len()].copy_from_slice(piece);
            length += piece.len();
        }
    }
    length
}

/// Reads the file `name` into the start of `into`, returning its length, or `None` if
/// there's no such file, it's longer than `into`, or the card fails.
pub fn read(name: &[u8], into: &mut [u8]) -> Option<usize> {
    let mounted = mounted()?;
    mounted.volume.read(&mut mounted.partition, name, into).ok()
}

/// Hands each file's name to `each`, in table order. Nothing if not mounted.
pub fn names(mut each: impl FnMut(&[u8])) {
    let Some(mounted) = mounted() else { return };
    for entry in mounted.volume.files() {
        each(entry.name());
    }
}

/// Deletes the file `name`.
pub fn delete(name: &[u8]) -> Result<(), SaveError> {
    let mounted = mounted().ok_or(SaveError::NotMounted)?;
    mounted.volume.delete(&mut mounted.partition, name).map_err(SaveError::Taiga)
}
