//! Moving the cursor, which follows the screen whichever way the addresses run, and what the
//! codes and entered numbers choose.

use actions::number::{Number, Step};
use actions::Action;
use editor::rows::{self, Place};

use super::{Choice, Entry, Outcome, Setting, Stage, Viewer, SETTINGS};
use crate::Memory;

impl Viewer {
    /// The cursor's row and place on it.
    fn spot(&self) -> (usize, usize) {
        let layout = self.layout();
        let row = layout.row_of(self.cursor);
        (row, layout.byte_at((self.cursor - layout.row_address(row)) as usize))
    }

    /// Puts the cursor on `row` at place `slot`, or the range's last byte if that's past it.
    fn put(&mut self, row: usize, slot: usize) {
        let layout = self.layout();
        let row = row.min(layout.total_rows() - 1);
        let address = layout.row_address(row) + layout.byte_at(slot.min(layout.bytes - 1)) as u64;
        self.cursor = address.min(self.config.range.end - 1);
    }

    /// Moves `by` lines down the screen, up if it's below 0.
    pub(super) fn lines(&mut self, by: isize) {
        let (row, slot) = self.spot();
        let by = if self.settings.bottom_to_top { -by } else { by };
        let last = self.layout().total_rows() as isize - 1;
        self.put((row as isize + by).clamp(0, last) as usize, slot);
    }

    /// Moves `by` places right on the row, left if it's below 0, stopping at its ends.
    pub(super) fn slots(&mut self, by: isize) {
        let (row, slot) = self.spot();
        let last = self.layout().bytes as isize - 1;
        self.put(row, (slot as isize + by).clamp(0, last) as usize);
    }

    /// One to the right, or from a row's end the next row's start, so typing carries on.
    fn next_slot(&mut self) {
        let (row, slot) = self.spot();
        let layout = self.layout();
        match slot + 1 {
            next if next < layout.bytes => self.put(row, next),
            _ if row + 1 < layout.total_rows() => self.put(row + 1, 0),
            _ => {}
        }
    }

    /// To the left or right end of the cursor's group, or from there the row's.
    pub(super) fn go_to_edge(&mut self, right: bool) {
        let (row, slot) = self.spot();
        let layout = self.layout();
        let group = self.settings.group_bytes().unwrap_or(layout.bytes);
        let (start, end) = (slot / group * group, (slot / group * group + group - 1).min(layout.bytes - 1));
        let to = match right {
            false if slot != start => start,
            false => 0,
            true if slot != end => end,
            true => layout.bytes - 1,
        };
        self.put(row, to);
    }

    /// Scrolls just enough that the cursor's row shows.
    pub(super) fn keep_in_view(&mut self) {
        let layout = self.layout();
        let row = layout.row_of(self.cursor);
        let rows = self.geometry.rows;
        let top = self.top().min(row).max((row + 1).saturating_sub(rows)).min(layout.total_rows().saturating_sub(rows));
        self.top = layout.row_address(top);
    }

    pub(super) fn trigger(&mut self, code: u8) {
        if self.stage == Stage::Bytes {
            let (_, stride) = self.targets();
            let (row, _) = self.spot();
            self.put(row, usize::from(code) * stride);
            self.stage = Stage::None;
            return;
        }
        if self.stage == Stage::Places {
            if let Some(landmark) = self.landmarks().get(usize::from(code)) {
                self.cursor = landmark.address;
            }
            self.stage = Stage::None;
            return;
        }
        if Some(code) == self.places_code() {
            self.stage = Stage::Places;
            return;
        }
        match rows::at(code) {
            Some(Place::Line(line)) if line < self.showing() => {
                let row = self.layout().row_on(line, self.top());
                let (_, slot) = self.spot();
                self.put(row, slot);
                self.stage = Stage::Bytes;
            }
            Some(Place::Start) => self.cursor = self.config.range.first,
            Some(Place::End) => self.cursor = self.config.range.end - 1,
            Some(Place::Address) => {
                self.entry = Entry::Address(Number::new(self.config.range.end - 1, false));
            }
            _ => {}
        }
    }

    pub(super) fn command(&mut self, code: u8) {
        let index = usize::from(code);
        if let Stage::Values(setting) = self.stage {
            if let Some(choice) = self.choices(setting).0.get(index).copied().flatten() {
                match choice {
                    Choice::Row(row) => self.settings.set_row(row),
                    Choice::Grouping(grouping) => self.settings.set_grouping(grouping),
                    Choice::View(view) => self.settings.set_view(view),
                    Choice::NextView => self.settings.set_view(self.settings.view.next()),
                }
                if !self.settings.numbers_allowed() {
                    self.settings.as_numbers = false;
                }
            }
            // The values stay up, to swap between, until RT's let go.
            return;
        }
        let settings = &mut self.settings;
        let flipped = match SETTINGS.get(index) {
            Some(Setting::Numbers) if settings.numbers_allowed() => {
                settings.set_numbers(!settings.as_numbers);
                true
            }
            Some(Setting::Vertical) => {
                settings.bottom_to_top = !settings.bottom_to_top;
                true
            }
            Some(Setting::Horizontal) => {
                settings.right_to_left = !settings.right_to_left;
                true
            }
            Some(Setting::Refresh) => {
                settings.refresh = settings.refresh.other();
                true
            }
            Some(&setting @ (Setting::Row | Setting::Grouping | Setting::View)) => {
                self.stage = Stage::Values(setting);
                false
            }
            _ => false,
        };
        if flipped {
            self.stage = Stage::Toggling;
        }
    }

    pub(super) fn enter_byte(&mut self, action: Action, mut number: Number, memory: &mut impl Memory) -> Outcome {
        match number.act(action, |_| true) {
            Step::Unchanged => return Outcome::Unchanged,
            Step::Changed => self.entry = Entry::Byte(number),
            Step::GivenUp => self.entry = Entry::None,
            Step::Finished => {
                self.entry = Entry::None;
                if let Some(value) = number.value() {
                    memory.write(self.cursor, value as u8);
                    self.next_slot();
                    self.keep_in_view();
                }
            }
        }
        Outcome::Changed
    }

    pub(super) fn enter_address(&mut self, action: Action, mut number: Number) -> Outcome {
        let range = self.config.range;
        let inside = |value: Option<i64>| value.is_some_and(|value| (range.first as i64..range.end as i64).contains(&value));
        match number.act(action, inside) {
            Step::Unchanged => return Outcome::Unchanged,
            Step::Changed => self.entry = Entry::Address(number),
            Step::GivenUp => self.entry = Entry::None,
            Step::Finished => {
                self.entry = Entry::None;
                // It can't finish on one outside.
                if let Some(value) = number.value() {
                    self.cursor = value as u64;
                    self.keep_in_view();
                }
            }
        }
        Outcome::Changed
    }
}
