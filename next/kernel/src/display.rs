//! Two screens of framebuffer: the one shown, and one out of sight to draw the next frame
//! on, swapped by switching the HVS's display list, which takes at the start of a frame
//! and so never tears.
//!
//! A frame goes: draw on `back`, noting each area drawn on; `present` flips to it; while
//! `waiting`, the flip hasn't taken yet; then `settle` copies the areas drawn on into the
//! buffer now hidden, so both match again for the next frame. The copy reads through the
//! cache, about 7 times quicker than uncached, after dropping what it holds of them:
//! nothing writes the screen through the cache, so nothing in it is ever newer than RAM.
//! What draws at any time, the console's text, writes both buffers instead.
//!
//! The second list is made on the first flip rather than at boot, as the firmware's own
//! list only shows a new framebuffer about 290 ms after the mailbox call returns. Until
//! then, or if flipping stops working, `present` copies what was drawn to the shown buffer.

use core::cell::UnsafeCell;

use damage::Rect;

use crate::board::display::{self as hvs_registers, OUR_LIST};
use crate::video::{DamageLog, Framebuffer, DAMAGE_RECTS};
use crate::{arch, board};

/// Enough to see a pattern in how flips take, and an even number, to end where it began.
const CHECK_FLIPS: u32 = 20;
/// How many frames that can't flip are described, while finding out why.
const REPORTED_FAILURES: u32 = 6;
/// Far longer than a frame, 16.7 ms.
const FLIP_TIMEOUT_MICROSECONDS: u32 = 100_000;
const BYTES_PER_PIXEL: usize = 4;
const BYTES_PER_KILOBYTE: usize = 1024;

#[derive(Debug)]
pub enum FlipError {
    /// The firmware gave room for only one screen.
    NoHiddenBuffer,
    /// The firmware's list doesn't show our framebuffer yet.
    NotReady,
    /// The firmware's list isn't the shape `hvs` can copy.
    Refused(hvs::Refused),
    /// Something other than a flip changed the list being shown, so the lists are made
    /// again on the next flip.
    ListChanged { found: u32, expected: u32 },
}

impl core::fmt::Display for FlipError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            FlipError::NoHiddenBuffer => write!(formatter, "the firmware gave room for only one screen"),
            FlipError::NotReady => write!(formatter, "the firmware's display list doesn't show our framebuffer yet"),
            FlipError::Refused(why) => write!(formatter, "the firmware's display list can't be copied: {why:?}"),
            FlipError::ListChanged { found, expected } => {
                write!(formatter, "something else changed the display list, to {found:#x} from {expected:#x}")
            }
        }
    }
}

struct Display {
    /// The firmware's buffer, then the other.
    buffers: [Framebuffer; 2],
    has_hidden: bool,
    /// The list showing each buffer, once made.
    lists: Option<[u32; 2]>,
    shown: usize,
    /// What the last frame drew on, to copy across once its flip has taken.
    to_copy: [Rect; DAMAGE_RECTS],
    to_copy_count: usize,
    flip_started: u32,
    /// Frames that couldn't flip, and the longest copy after one that did, since the last
    /// check.
    unflipped: u32,
    slowest_settle: u32,
}

impl Display {
    fn lists(&mut self) -> Result<[u32; 2], FlipError> {
        if let Some(lists) = self.lists {
            return Ok(lists);
        }
        if !self.has_hidden {
            return Err(FlipError::NoHiddenBuffer);
        }
        let firmware = hvs_registers::list();
        let words = hvs_registers::read_list(firmware);
        if hvs::pixels(&words) != hvs_registers::bus_address(&self.buffers[0]) {
            return Err(FlipError::NotReady);
        }
        let ours = hvs::showing(&words, hvs_registers::bus_address(&self.buffers[1])).map_err(FlipError::Refused)?;
        hvs_registers::write_list(OUR_LIST, &ours);
        let lists = [firmware, OUR_LIST];
        self.lists = Some(lists);
        Ok(lists)
    }

    /// Shows the other buffer from the start of the next frame.
    fn flip(&mut self) -> Result<(), FlipError> {
        let lists = self.lists()?;
        let (found, expected) = (hvs_registers::list(), lists[self.shown]);
        if found != expected {
            // The firmware puts its own list back once after a framebuffer is asked for,
            // about 290 ms later, which shows the first buffer.
            self.lists = None;
            self.shown = 0;
            return Err(FlipError::ListChanged { found, expected });
        }
        self.shown = 1 - self.shown;
        hvs_registers::show_list(lists[self.shown]);
        Ok(())
    }

    /// Whether the last flip has taken.
    fn flipped(&self) -> bool {
        self.lists.is_some_and(|lists| hvs_registers::shown_list() == lists[self.shown])
    }

    fn shown(&self) -> &Framebuffer {
        &self.buffers[self.shown]
    }

    /// The buffer not shown, or the only one if there's no other.
    fn hidden_index(&self) -> usize {
        if self.has_hidden { 1 - self.shown } else { self.shown }
    }

    fn hidden(&self) -> &Framebuffer {
        &self.buffers[self.hidden_index()]
    }
}

/// Copies an area of one buffer to the same place in another of the same shape, reading
/// through the cache, after dropping whatever it holds of it.
fn copy_area(from: &Framebuffer, to: &Framebuffer, area: Rect) {
    let source = board::physical_address(from);
    let row_bytes = area.width() * BYTES_PER_PIXEL;
    for y in area.top..area.bottom {
        let offset = y * from.pitch + area.left * BYTES_PER_PIXEL;
        arch::clean_and_invalidate_data_cache(source + offset, row_bytes);
        // SAFETY: the area is inside both buffers, which are the same shape and apart.
        unsafe { core::ptr::copy_nonoverlapping((source + offset) as *const u32, (to.base + offset) as *mut u32, area.width()) };
    }
}

struct Shared(UnsafeCell<Option<Display>>);

// SAFETY: the kernel runs on one core with interrupts masked, so nothing can use this at
// the same time. That must change if either of those does.
unsafe impl Sync for Shared {}

static DISPLAY: Shared = Shared(UnsafeCell::new(None));

/// What the animation's drawing touches, frame by frame.
static DAMAGE: DamageLog = DamageLog::new();

/// The most a frame has touched since the last check: its bytes, and how many areas.
struct Largest(UnsafeCell<(usize, usize)>);

// SAFETY: as for `Shared`.
unsafe impl Sync for Largest {}

static LARGEST: Largest = Largest(UnsafeCell::new((0, 0)));

fn display() -> &'static mut Option<Display> {
    // SAFETY: see `Shared`, and no caller keeps this across another call to it.
    unsafe { &mut *DISPLAY.0.get() }
}

/// The buffer for the next frame to draw on, noting what it draws: the hidden one, or
/// `only` if there's no display.
pub fn back(only: &Framebuffer) -> Framebuffer {
    let buffer = display().as_ref().map_or(only, Display::hidden);
    Framebuffer { damage: Some(&DAMAGE), ..*buffer }
}

/// The framebuffer for text drawn at any time rather than a frame at a time, such as the
/// console's: the first buffer, writing the other too, and noting nothing, or `only` if
/// there's no display.
pub fn both(only: &Framebuffer) -> Framebuffer {
    let first = display().as_ref().map_or(only, |display| &display.buffers[0]);
    Framebuffer { damage: None, mirror: mirror(), ..*first }
}

/// Where else text drawn at any time should go: the other buffer, if there is one.
pub fn mirror() -> Option<usize> {
    display().as_ref().filter(|display| display.has_hidden).map(|display| display.buffers[1].base)
}

/// Makes the hidden buffer match the shown one, before the first frame.
pub fn match_hidden() {
    DAMAGE.drain(|_| {});
    if let Some(display) = display().as_ref().filter(|display| display.has_hidden) {
        let shown = display.shown();
        copy_area(shown, display.hidden(), Rect::new(0, 0, shown.width, shown.height));
    }
}

/// Ends a frame's drawing, showing what it drew from the start of the next frame. Returns
/// whether a flip is now waiting to take, after which `settle` must be called.
pub fn present() -> bool {
    let mut drawn = [Rect::default(); DAMAGE_RECTS];
    let mut count = 0;
    DAMAGE.drain(|rect| {
        drawn[count] = rect;
        count += 1;
    });
    note_largest(&drawn[..count]);
    let Some(display) = display().as_mut() else { return false };
    if count == 0 || !display.has_hidden {
        return false;
    }
    // Fixed before flipping, which changes which is hidden, or may find the firmware has.
    let drawn_on = display.hidden_index();
    match display.flip() {
        Ok(()) => {
            (display.to_copy, display.to_copy_count, display.flip_started) = (drawn, count, board::microseconds());
            true
        }
        Err(error) => {
            if !matches!(error, FlipError::NotReady) {
                display.unflipped += 1;
                if display.unflipped <= REPORTED_FAILURES {
                    println!("Display: a frame couldn't flip, as {error}. It was copied to the screen instead, and the next will try again.");
                }
            }
            // Whichever is showing, both must match for the next frame, so the frame goes
            // to the other: to the screen, as before flipping, or to the hidden one.
            for area in &drawn[..count] {
                copy_area(&display.buffers[drawn_on], &display.buffers[1 - drawn_on], *area);
            }
            false
        }
    }
}

/// Whether the flip `present` asked for hasn't taken yet, and hasn't been waited on for
/// far longer than a frame.
pub fn waiting() -> bool {
    display().as_ref().is_some_and(|display| {
        display.to_copy_count > 0 && !display.flipped() && board::microseconds().wrapping_sub(display.flip_started) < FLIP_TIMEOUT_MICROSECONDS
    })
}

/// Copies what the last frame drew into the buffer now hidden, so the next frame starts
/// from what's shown.
pub fn settle() {
    let Some(display) = display().as_mut() else { return };
    let took = timed(|| {
        for index in 0..display.to_copy_count {
            copy_area(display.shown(), display.hidden(), display.to_copy[index]);
        }
    });
    display.slowest_settle = display.slowest_settle.max(took);
    display.to_copy_count = 0;
}

/// Notes how much a frame drew on, for the check to report.
fn note_largest(drawn: &[Rect]) {
    let bytes = drawn.iter().map(|area| area.area() * BYTES_PER_PIXEL).sum();
    // SAFETY: see `Largest`, and nothing keeps this across another call.
    let largest = unsafe { &mut *LARGEST.0.get() };
    if bytes > largest.0 {
        *largest = (bytes, drawn.len());
    }
}

/// Keeps the framebuffer the firmware shows, and the hidden one if it gave room for it.
pub fn keep(shown: &Framebuffer, hidden: Option<&Framebuffer>) {
    let has_hidden = hidden.is_some();
    let hidden = hidden.unwrap_or(shown);
    *display() = Some(Display {
        buffers: [Framebuffer { ..*shown }, Framebuffer { ..*hidden }],
        has_hidden,
        lists: None,
        shown: 0,
        to_copy: [Rect::default(); DAMAGE_RECTS],
        to_copy_count: 0,
        flip_started: 0,
        unflipped: 0,
        slowest_settle: 0,
    });
}

fn timed(work: impl FnOnce()) -> u32 {
    let started = board::microseconds();
    work();
    board::microseconds().wrapping_sub(started).max(1)
}

/// Says how flipping has gone since the last check, then flips back and forth, and says
/// how long each took to take and where the scan was. The frames keep both buffers the
/// same, apart from what the hidden one has had drawn since the last flip, which shows
/// in every other flip here, and goes out with the next frame as usual.
pub fn check() {
    let Some(display) = display().as_mut() else {
        println!("Display: no framebuffer, so flipping wasn't checked.");
        return;
    };
    println!(
        "Display: since the last check, {} frame(s) couldn't flip, and the longest copy after a flip took {} us.",
        core::mem::take(&mut display.unflipped),
        core::mem::take(&mut display.slowest_settle)
    );
    // SAFETY: as in `frame_drawn`.
    let (bytes, areas) = core::mem::take(unsafe { &mut *LARGEST.0.get() });
    println!("Display: the most a frame has drawn on since the last check: {} KB, in {areas} area(s).", bytes / BYTES_PER_KILOBYTE);
    let (mut slowest, mut latest_line, mut late) = (0, 0, 0);
    for _ in 0..CHECK_FLIPS {
        if let Err(error) = display.flip() {
            println!("Display: couldn't flip, as {error}.");
            return;
        }
        let start = board::microseconds();
        loop {
            let took = board::microseconds().wrapping_sub(start);
            if display.flipped() {
                slowest = slowest.max(took);
                latest_line = latest_line.max(hvs_registers::line());
                break;
            }
            if took > FLIP_TIMEOUT_MICROSECONDS {
                late += 1;
                break;
            }
        }
    }
    println!(
        "Display: {CHECK_FLIPS} flips through the HVS's display list, {late} late: each took within {slowest} us, by line {latest_line} of the next frame."
    );
}
