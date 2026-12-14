//! The table of instructions drawn over the whole editor while the right trigger's held: every
//! group in a grid, with each instruction's whole code and mnemonic, and under it, once a
//! group's button is pressed, that group again with what each does, as the others fade. Eight
//! full groups with their descriptions don't fit on the screen at once, so the descriptions
//! wait for the first press: 2026-12-11, when the table filled out.

use actions::codes::BUTTONS;
use editor::reference;
use editor::table::{COMMANDS, GROUPS, RUN_GROUP, RUN_GROUP_NAME};
use gip::Button;

use super::{put, ACCENT, CELL_WIDTH, LEFT, TEXT_COLOR};
use crate::scene::button_pictures::{self, Shade};
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};

pub(super) const HEADING_ROW: usize = 1;
/// The grid: four groups across, two down, the run group last.
pub(super) const COLUMNS: usize = 4;
pub(super) const COLUMN_WIDTH: usize = 472;
pub(super) const TOP: usize = 90;
/// From a group's name to its first instruction, and from one instruction to the next.
const LINE_HEIGHT: usize = 34;
/// From one group's top to the next one's below it: its name and eight instructions.
pub(super) const GROUP_HEIGHT: usize = 9 * LINE_HEIGHT;
/// Where the chosen group is shown again with what each instruction does, under the grid.
pub(super) const DETAILS_TOP: usize = TOP + 2 * GROUP_HEIGHT + 16;
const HINT: &[u8] = b"Press a group's button to see what each of its instructions does.";
/// From one button of a code to the next.
const BUTTON_STEP: usize = button_pictures::PIXELS + 4;
/// Where an instruction's mnemonic starts, after its code.
const MNEMONIC_LEFT: usize = 2 * BUTTON_STEP + 12;
/// Where what it does starts, after the longest mnemonic and a space.
const SHORT_LEFT: usize = MNEMONIC_LEFT + 7 * CELL_WIDTH;
pub(super) const DIM: Color = 0xFF9A_9A9A;
const FADED: Color = 0xFF40_4040;

/// One group: its name, then each entry's code, its name, if it has one, and what it does,
/// if `with_short`. A command has no name, so what it does goes in its place either way.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_entries<'a>(framebuffer: &Framebuffer, place: usize, name: &str, entries: impl Iterator<Item = (Option<&'a str>, &'a str, Button)>, left: usize, top: usize, faded: bool, with_short: bool) {
    let shade = if faded { Shade::Faded } else { Shade::Full };
    let color = |usual| if faded { FADED } else { usual };
    text::draw_scaled(framebuffer, left, top, 1, name.as_bytes(), color(ACCENT));
    for (row, (mnemonic, short, second)) in entries.enumerate() {
        let text_top = top + (row + 1) * LINE_HEIGHT;
        let picture_top = text_top + (text::height(1) - button_pictures::PIXELS) / 2;
        for (step, button) in [BUTTONS[place], second].into_iter().enumerate() {
            button_pictures::draw(framebuffer, left + step * BUTTON_STEP, picture_top, button, shade);
        }
        let short_left = match mnemonic {
            Some(mnemonic) => {
                text::draw_scaled(framebuffer, left + MNEMONIC_LEFT, text_top, 1, mnemonic.as_bytes(), color(TEXT_COLOR));
                SHORT_LEFT
            }
            None => MNEMONIC_LEFT,
        };
        if with_short || mnemonic.is_none() {
            text::draw_scaled(framebuffer, left + short_left, text_top, 1, short.as_bytes(), color(DIM));
        }
    }
}

/// The group whose first button is at `place`, as entries to draw: an instruction group, or
/// the run group's commands.
fn draw_place(framebuffer: &Framebuffer, place: usize, left: usize, top: usize, faded: bool, with_short: bool) {
    match &GROUPS[place] {
        Some(group) => {
            let items = group.items.iter().zip(BUTTONS).filter_map(|(item, button)| item.map(|mnemonic| (Some(mnemonic), reference::find(mnemonic).map_or("", |entry| entry.short), button)));
            draw_entries(framebuffer, place, group.name, items, left, top, faded, with_short);
        }
        None if place == RUN_GROUP => {
            let commands = COMMANDS.iter().zip(BUTTONS).filter_map(|(command, button)| command.map(|(_, short)| (None, short, button)));
            draw_entries(framebuffer, RUN_GROUP, RUN_GROUP_NAME, commands, left, top, faded, with_short);
        }
        None => {}
    }
}

/// Draws it all, with `first` the place of the group's button pressed, if one has been.
pub fn draw(framebuffer: &Framebuffer, first: Option<usize>) {
    framebuffer.fill(BLACK);
    put(framebuffer, LEFT, HEADING_ROW, b"Insert an instruction", ACCENT);
    // The instruction groups in their buttons' order, then running.
    let places = (0..BUTTONS.len()).filter(|&place| GROUPS[place].is_some()).chain([RUN_GROUP]);
    for (index, place) in places.enumerate() {
        let (left, top) = (LEFT + index % COLUMNS * COLUMN_WIDTH, TOP + index / COLUMNS * GROUP_HEIGHT);
        draw_place(framebuffer, place, left, top, first.is_some_and(|first| first != place), false);
    }
    match first {
        Some(place) => draw_place(framebuffer, place, LEFT, DETAILS_TOP, false, true),
        None => text::draw_scaled(framebuffer, LEFT, DETAILS_TOP, 1, HINT, DIM),
    }
}
