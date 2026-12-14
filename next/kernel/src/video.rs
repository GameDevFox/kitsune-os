//! Drawing into a framebuffer. Knows nothing about how a board provides one.

use core::cell::UnsafeCell;
use core::ptr::{read_volatile, write_volatile};

use damage::{Damage, Rect};

/// 32 bits per pixel, as `0xAARRGGBB`.
pub type Color = u32;

pub const BLACK: Color = 0xFF00_0000;

const BYTES_PER_PIXEL: usize = 4;
/// Separate areas a frame's damage keeps before merging them, more than a frame draws.
pub const DAMAGE_RECTS: usize = 16;

/// Where a framebuffer notes what it draws on, for copying it to the other buffer after
/// a flip: see `display.rs`.
pub struct DamageLog(UnsafeCell<Damage<DAMAGE_RECTS>>);

// SAFETY: the kernel runs on one core with interrupts masked, so nothing can use this at
// the same time. That must change if either of those does.
unsafe impl Sync for DamageLog {}

impl DamageLog {
    pub const fn new() -> Self {
        Self(UnsafeCell::new(Damage::new()))
    }

    fn add(&self, rect: Rect) {
        // SAFETY: see above, and nothing keeps this across another use of the log.
        unsafe { (*self.0.get()).add(rect) };
    }

    /// Hands over each area drawn on since the last time, and forgets them.
    pub fn drain(&self, mut each: impl FnMut(Rect)) {
        // SAFETY: as in `add`; `each` is given copies.
        let damage = unsafe { &mut *self.0.get() };
        for rect in damage.rects() {
            each(*rect);
        }
        damage.clear();
    }
}

pub struct Framebuffer {
    /// Must be the address of `pitch * height` bytes of writable memory.
    pub base: usize,
    pub width: usize,
    pub height: usize,
    /// Bytes per row, which can be more than `width * BYTES_PER_PIXEL`.
    pub pitch: usize,
    /// Where to note what's drawn, if anywhere.
    pub damage: Option<&'static DamageLog>,
    /// Another buffer of the same shape that every write also goes to, for drawing that
    /// happens at any time and so must land in both of the buffers flipped between.
    pub mirror: Option<usize>,
}

impl Framebuffer {
    /// Draws a run of pixels along one row, ignoring anything off the screen.
    pub fn put_row(&self, x: usize, y: usize, colors: impl Iterator<Item = Color>) {
        if y >= self.height {
            return;
        }
        let row = self.base + y * self.pitch;
        let mirror_row = self.mirror.map(|base| base + y * self.pitch);
        let mut end = x;
        for (column, color) in (x..self.width).zip(colors) {
            // SAFETY: `y` was checked above, and `zip` stops at the row's end. A mirror is
            // the same shape.
            unsafe {
                write_volatile((row + column * BYTES_PER_PIXEL) as *mut u32, color);
                if let Some(mirror_row) = mirror_row {
                    write_volatile((mirror_row + column * BYTES_PER_PIXEL) as *mut u32, color);
                }
            }
            end = column + 1;
        }
        self.drew(Rect { left: x, top: y, right: end, bottom: y + 1 });
    }

    /// Reads a run of pixels along one row. Anything off the screen stays as it was.
    pub fn get_row(&self, x: usize, y: usize, colors: &mut [Color]) {
        if y >= self.height {
            return;
        }
        let row = self.base + y * self.pitch;
        for (column, color) in (x..self.width).zip(colors) {
            // SAFETY: `y` was checked above, and `zip` stops at the row's end.
            *color = unsafe { read_volatile((row + column * BYTES_PER_PIXEL) as *const u32) };
        }
    }

    pub fn fill(&self, color: Color) {
        self.fill_rect(0, 0, self.width, self.height, color);
    }

    /// Fills a rectangle, clipped to the screen. Volatile, because the display
    /// hardware reads this memory and the compiler doesn't know that.
    pub fn fill_rect(&self, x: usize, y: usize, width: usize, height: usize, color: Color) {
        let right = x.saturating_add(width).min(self.width);
        let bottom = y.saturating_add(height).min(self.height);

        for base in core::iter::once(self.base).chain(self.mirror) {
            for row in y..bottom {
                for column in x..right {
                    let address = base + row * self.pitch + column * BYTES_PER_PIXEL;
                    // SAFETY: the bounds above keep this inside the framebuffer, and a
                    // mirror is the same shape.
                    unsafe { write_volatile(address as *mut u32, color) };
                }
            }
        }
        self.drew(Rect { left: x, top: y, right, bottom });
    }

    fn drew(&self, rect: Rect) {
        if let Some(log) = self.damage {
            log.add(rect);
        }
    }

    /// Notes an area as drawn on, clipped to the screen, for a drawer that draws through a
    /// copy without the log, as noting each of its many small writes costs more.
    pub fn note_drawn(&self, left: isize, top: isize, width: usize, height: usize) {
        self.drew(Rect::clipped(left, top, width, height, self.width, self.height));
    }
}
