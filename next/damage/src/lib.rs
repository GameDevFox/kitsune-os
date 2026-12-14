//! The parts of the screen a frame drew on, kept as a short list of rectangles, so that
//! after a flip just those can be copied to the other buffer. A cut-down form of what
//! compositors keep as damage, such as pixman's regions: here rectangles that overlap or
//! touch merge into the box around them, and once the list is full a new one merges with
//! whichever grows least, so it may cover more than was drawn, never less.
#![cfg_attr(not(test), no_std)]

/// Pixels from `left` and `top`, up to but not including `right` and `bottom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

impl Rect {
    pub fn new(left: usize, top: usize, width: usize, height: usize) -> Self {
        Self { left, top, right: left + width, bottom: top + height }
    }

    /// The part of an area, which may start off the screen to the left or above, that's on
    /// a screen `screen_width` by `screen_height`.
    pub fn clipped(left: isize, top: isize, width: usize, height: usize, screen_width: usize, screen_height: usize) -> Self {
        let clip = |start: isize, length: usize, limit: usize| {
            let limit = limit as isize;
            (start.clamp(0, limit) as usize, start.saturating_add(length as isize).clamp(0, limit) as usize)
        };
        let (left, right) = clip(left, width, screen_width);
        let (top, bottom) = clip(top, height, screen_height);
        Self { left, top, right, bottom }
    }

    pub fn width(&self) -> usize {
        self.right - self.left
    }

    pub fn height(&self) -> usize {
        self.bottom - self.top
    }

    pub fn area(&self) -> usize {
        self.width() * self.height()
    }

    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    fn union(&self, other: &Rect) -> Rect {
        Rect { left: self.left.min(other.left), top: self.top.min(other.top), right: self.right.max(other.right), bottom: self.bottom.max(other.bottom) }
    }

    /// Whether the two share any pixel, or an edge, so their box covers little else.
    fn meets(&self, other: &Rect) -> bool {
        self.left <= other.right && other.left <= self.right && self.top <= other.bottom && other.top <= self.bottom
    }
}

/// Up to `N` rectangles, which never overlap or touch each other.
pub struct Damage<const N: usize> {
    rects: [Rect; N],
    count: usize,
    /// The latest area, growing while what's added meets it, as an image's runs and rows
    /// do, so drawing one costs a merge into the list once rather than once a run.
    pending: Rect,
}

impl<const N: usize> Default for Damage<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Damage<N> {
    pub const fn new() -> Self {
        const NOTHING: Rect = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        Self { rects: [NOTHING; N], count: 0, pending: NOTHING }
    }

    pub fn rects(&mut self) -> &[Rect] {
        let pending = core::mem::take(&mut self.pending);
        self.merge(pending);
        &self.rects[..self.count]
    }

    pub fn clear(&mut self) {
        self.count = 0;
        self.pending = Rect::default();
    }

    pub fn add(&mut self, rect: Rect) {
        if rect.is_empty() {
            return;
        }
        if self.pending.is_empty() || self.pending.meets(&rect) {
            self.pending = if self.pending.is_empty() { rect } else { self.pending.union(&rect) };
            return;
        }
        let finished = core::mem::replace(&mut self.pending, rect);
        self.merge(finished);
    }

    /// Takes `rect` into the list.
    fn merge(&mut self, rect: Rect) {
        if rect.is_empty() {
            return;
        }
        let mut growing = rect;
        // Each merge can reach others, so take in any it meets until none are left.
        while let Some(index) = self.rects().iter().position(|existing| existing.meets(&growing)) {
            growing = growing.union(&self.rects[index]);
            self.remove(index);
        }
        if self.count == N {
            let cheapest = (0..self.count).min_by_key(|&index| self.rects[index].union(&growing).area() - self.rects[index].area()).expect("N is more than 0");
            let merged = self.rects[cheapest].union(&growing);
            self.remove(cheapest);
            // The box around both may now meet others.
            return self.merge(merged);
        }
        self.rects[self.count] = growing;
        self.count += 1;
    }

    fn remove(&mut self, index: usize) {
        self.count -= 1;
        self.rects[index] = self.rects[self.count];
    }
}
