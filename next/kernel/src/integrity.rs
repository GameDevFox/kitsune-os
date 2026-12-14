//! Watches the kernel's code and constants for changes, which nothing should make: a page at
//! a time, about once a frame, as the CPU sees it and as RAM holds it. The sums to compare
//! with come from the build, in `KERNEL_PAGE_SUMS`, so a change made while loading or
//! booting shows in the first sweep, at boot. `integrity` has the logic and the reasons.

use core::cell::UnsafeCell;
use core::ptr::{addr_of, read_volatile};

use integrity::{sum, Change, Watch, PAGE_BYTES, UNFILLED, WORD_BYTES};

use crate::{board, time};

/// The most of the kernel that's watched: its code and constants, which are in its file on
/// the card, which `link.ld` keeps to 2 MB. The table is in the file too, so it's no bigger.
const KERNEL_ROOM_BYTES: usize = 0x20_0000;
const MOST_PAGES: usize = KERNEL_ROOM_BYTES / PAGE_BYTES;
/// About a frame, so a full sweep takes about a second.
const CHECK_EVERY_MICROSECONDS: u32 = 16_667;
/// Reports give seconds to a tenth.
const MICROSECONDS_PER_TENTH: u64 = 100_000;
const TENTHS_PER_SECOND: u64 = 10;
const BYTES_PER_KILOBYTE: usize = 1024;

extern "C" {
    static __text_start: u8;
    static __rodata_start: u8;
    static __rodata_end: u8;
}

/// Each page's sum, which `scripts/page-sums.py` writes into the image. It must be in
/// `.data`, outside what's watched, so it starts as something other than zero.
#[no_mangle]
static mut KERNEL_PAGE_SUMS: [u64; MOST_PAGES] = [UNFILLED; MOST_PAGES];

struct Shared<T>(UnsafeCell<T>);

// SAFETY: the kernel runs on one core with interrupts masked, so nothing can use these at
// the same time. That must change if either of those does.
unsafe impl<T> Sync for Shared<T> {}

static SEEN_BY_CPU: Shared<[u64; MOST_PAGES]> = Shared(UnsafeCell::new([0; MOST_PAGES]));
static IN_RAM: Shared<[u64; MOST_PAGES]> = Shared(UnsafeCell::new([0; MOST_PAGES]));
/// The watch, when it last checked a page, by `board::microseconds`, and when the kernel
/// started, by `time::uptime_microseconds`, which doesn't wrap.
static WATCH: Shared<Option<(Watch<'static>, u32, u64)>> = Shared(UnsafeCell::new(None));

fn text_start() -> usize {
    addr_of!(__text_start) as usize
}

fn rodata_start() -> usize {
    addr_of!(__rodata_start) as usize
}

fn rodata_end() -> usize {
    addr_of!(__rodata_end) as usize
}

/// A page's first address, and how many bytes of it are watched: the last may be short.
fn page_span(page: usize) -> (usize, usize) {
    let start = text_start() + page * PAGE_BYTES;
    (start, PAGE_BYTES.min(rodata_end() - start))
}

fn sum_at(address: usize, bytes: usize) -> u64 {
    // SAFETY: inside the kernel's code and constants, mapped in both views, and read only.
    sum((0..bytes / WORD_BYTES).map(|word| unsafe { read_volatile((address + word * WORD_BYTES) as *const u64) }))
}

/// A page's sums as the CPU sees it and as RAM holds it.
fn sums(page: usize) -> (u64, u64) {
    let (start, bytes) = page_span(page);
    (sum_at(start, bytes), sum_at(board::uncached(start), bytes))
}

/// `since_start` is how long after the kernel started it was found, or none for at boot.
fn report(change: Change, since_start: Option<u64>) {
    let (start, bytes) = page_span(change.page);
    let section = match (start < rodata_start(), start + bytes > rodata_start()) {
        (true, true) => ".text and .rodata",
        (true, false) => ".text",
        _ => ".rodata",
    };
    let views = match (change.seen_by_cpu, change.in_ram) {
        (true, true) => "as the CPU sees it and in RAM",
        (true, false) => "as the CPU sees it, not yet in RAM",
        _ => "in RAM, not yet as the CPU sees it",
    };
    print!("Integrity: the kernel's page at {start:#x}, in {section}, changed {views}, ");
    match since_start {
        None => println!("at boot."),
        Some(microseconds) => {
            let tenths = microseconds / MICROSECONDS_PER_TENTH;
            println!("{}.{} s after the kernel started.", tenths / TENTHS_PER_SECOND, tenths % TENTHS_PER_SECOND);
        }
    }
}

/// Starts watching, and checks every page once, which reports anything changed since the
/// build, such as while loading. Without the build's sums, it starts from what's there now.
pub fn start() {
    // Called first thing, so close enough to when the kernel started.
    let started = time::uptime_microseconds();
    let pages = (rodata_end() - text_start()).div_ceil(PAGE_BYTES);
    // SAFETY: see `Shared`; these are only borrowed here, once, for the watch to keep.
    let (cpu, ram, watch) = unsafe { (&mut *SEEN_BY_CPU.0.get(), &mut *IN_RAM.0.get(), &mut *WATCH.0.get()) };
    let (cpu, ram) = (&mut cpu[..pages], &mut ram[..pages]);
    // SAFETY: nothing writes the table; the build script fills it in the image.
    let built = |page: usize| unsafe { read_volatile(addr_of!(KERNEL_PAGE_SUMS[page])) };
    let from_build = built(0) != UNFILLED;
    for page in 0..pages {
        let expected = if from_build { built(page) } else { sums(page).0 };
        cpu[page] = expected;
        ram[page] = expected;
    }
    let mut checking = Watch::new(cpu, ram);
    for page in 0..pages {
        let (seen_by_cpu, in_ram) = sums(page);
        if let Some(change) = checking.check(page, seen_by_cpu, in_ram) {
            report(change, None);
        }
    }
    let kilobytes = (rodata_end() - text_start()) / BYTES_PER_KILOBYTE;
    let against = if from_build { "the build's sums" } else { "what was there at boot, as the build gave no sums" };
    println!("Integrity: watching the kernel's {kilobytes} KB of code and constants, a page a frame, against {against}.");
    *watch = Some((checking, board::microseconds(), started));
}

/// Checks the next page, if it's been about a frame since the last.
pub fn poll() {
    // SAFETY: see `Shared`, and nothing keeps this across another call to it.
    let Some((watch, last, started)) = (unsafe { &mut *WATCH.0.get() }) else { return };
    let now = board::microseconds();
    // The timer's count wraps around, which wrapping subtraction handles.
    if now.wrapping_sub(*last) < CHECK_EVERY_MICROSECONDS {
        return;
    }
    *last = now;
    let page = watch.next_page();
    let (seen_by_cpu, in_ram) = sums(page);
    if let Some(change) = watch.check(page, seen_by_cpu, in_ram) {
        report(change, Some(time::uptime_microseconds() - *started));
    }
}
