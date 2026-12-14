//! A bar that fills in the bottom right corner while something is held, for an action that
//! needs holding for `HOLD_MICROSECONDS` to happen, and puts back what was under it if it's
//! let go early. It was how View left a scene, from 2026-12-08, until the user made View
//! leave at once, as Escape does, on 2026-12-09, keeping this for something else later.
//! Nothing uses it now.
#![allow(dead_code)]

use crate::board;
use crate::video::{Color, Framebuffer};

const HOLD_MICROSECONDS: u32 = 1_500_000;
const BAR_WIDTH: usize = 240;
const BAR_HEIGHT: usize = 6;
/// From the screen's right and bottom edges.
const MARGIN: usize = 12;
const BAR_PIXELS: usize = BAR_WIDTH * BAR_HEIGHT;
const FILLED: Color = 0xFFFB_923C;
const EMPTY: Color = 0xFF40_4040;

pub struct HoldBar {
    /// When the hold started, while it lasts.
    since: Option<u32>,
    /// Whether this hold has already finished, so it waits for a let go.
    done: bool,
    /// What the bar covers, while it's showing.
    under: Option<[Color; BAR_PIXELS]>,
}

fn bar_place(framebuffer: &Framebuffer) -> (usize, usize) {
    (framebuffer.width.saturating_sub(BAR_WIDTH + MARGIN), framebuffer.height.saturating_sub(BAR_HEIGHT + MARGIN))
}

impl HoldBar {
    pub const fn new() -> Self {
        Self { since: None, done: false, under: None }
    }

    /// One frame, after the scene's, on the buffer it drew on, with whether the thing is
    /// `held` now. Returns whether it has just been held long enough.
    pub fn frame(&mut self, framebuffer: &Framebuffer, held: bool) -> bool {
        if !held {
            self.since = None;
            self.done = false;
            self.restore(framebuffer);
            return false;
        }
        if self.done {
            return false;
        }
        let now = board::microseconds();
        let elapsed = now.wrapping_sub(*self.since.get_or_insert(now));
        if elapsed >= HOLD_MICROSECONDS {
            self.done = true;
            self.restore(framebuffer);
            return true;
        }
        self.draw(framebuffer, elapsed);
        false
    }

    fn draw(&mut self, framebuffer: &Framebuffer, elapsed: u32) {
        let (left, top) = bar_place(framebuffer);
        if self.under.is_none() {
            let mut under = [0; BAR_PIXELS];
            for (row, pixels) in under.chunks_exact_mut(BAR_WIDTH).enumerate() {
                framebuffer.get_row(left, top + row, pixels);
            }
            self.under = Some(under);
        }
        let filled = (BAR_WIDTH as u64 * u64::from(elapsed) / u64::from(HOLD_MICROSECONDS)) as usize;
        framebuffer.fill_rect(left, top, filled, BAR_HEIGHT, FILLED);
        framebuffer.fill_rect(left + filled, top, BAR_WIDTH - filled, BAR_HEIGHT, EMPTY);
    }

    fn restore(&mut self, framebuffer: &Framebuffer) {
        let Some(under) = self.under.take() else { return };
        let (left, top) = bar_place(framebuffer);
        for (row, pixels) in under.chunks_exact(BAR_WIDTH).enumerate() {
            framebuffer.put_row(left, top + row, pixels.iter().copied());
        }
    }
}
