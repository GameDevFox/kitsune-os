//! The word editor's codes on LT: each line's in the margin, then the picked line's words'.

use actions::codes::{Open, BUTTONS};
use document::moving::word_buttons;
use document::starts;
use editor::rows;
use gip::Button;

use super::{columns, document, WordEditor, CELL_WIDTH, CODE_STEP, FIRST_ROW, LEFT, ROW_HEIGHT, TEXT_LEFT};
use crate::scene::button_pictures::{self, Shade};
use crate::video::{Framebuffer, BLACK};

impl WordEditor {
    /// LT's codes: each line's in the margin, or, once a line's picked, each of its words'
    /// just before the word, covering the end of the one before rather than its own start,
    /// the user's choice: a word's start is what's read. The first goes in the margin.
    pub(super) fn draw_codes(&self, framebuffer: &Framebuffer, open: Open) {
        let document = document();
        let top = self.moving.top();
        let shade = |first: usize| if open.first.is_some_and(|chosen| chosen != first) { Shade::Faded } else { Shade::Full };
        let Some(line) = self.moving.stage() else {
            for line in 0..self.moving.showing(document) {
                for (step, button) in rows::buttons(line).into_iter().enumerate() {
                    button_pictures::draw(framebuffer, LEFT + step * CODE_STEP, picture_top(FIRST_ROW + line), button, shade(rows::first(line)));
                }
            }
            return;
        };
        let Some(screen_row) = line.checked_sub(top).filter(|&row| row < self.rows()).map(|row| FIRST_ROW + row) else { return };
        let count = self.moving.count_on(document, line);
        let mut nth = 0;
        starts(document, columns(framebuffer), |_, on, column| {
            if on != line {
                return;
            }
            let (buttons, length) = word_buttons(count, nth);
            let first = place_of(buttons[0]);
            let left = TEXT_LEFT + column * CELL_WIDTH - length * CODE_STEP;
            framebuffer.fill_rect(left, screen_row * ROW_HEIGHT, length * CODE_STEP, ROW_HEIGHT, BLACK);
            for (step, &button) in buttons[..length].iter().enumerate() {
                button_pictures::draw(framebuffer, left + step * CODE_STEP, picture_top(screen_row), button, if length == 1 { Shade::Full } else { shade(first) });
            }
            nth += 1;
        });
    }
}

/// A button's place in `BUTTONS`, as a code's first button is given.
fn place_of(button: Button) -> usize {
    BUTTONS.iter().position(|&each| each == button).unwrap_or(0)
}

/// Where a button picture goes on a line of the screen.
fn picture_top(screen_row: usize) -> usize {
    screen_row * ROW_HEIGHT + (ROW_HEIGHT - button_pictures::PIXELS) / 2
}
