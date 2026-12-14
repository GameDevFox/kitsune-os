//! Going further than the screen: the left trigger's codes that aren't a row's, under the
//! selected instruction while it's held, and the address being entered to jump to.

use core::fmt::Write;

use actions::codes::{BUTTONS, Open};
use actions::number::Number;
use editor::rows::{Place, FURTHER};
use editor::Text;

use super::{put, row_top, ACCENT, BAD, CELL_WIDTH, CODE_STEP, DIM, FADED, FIRST_PROGRAM_ROW, INSTRUCTION_BYTES, PANEL_LEFT, ROW_HEIGHT, TEXT_COLOR};
use crate::scene::button_pictures::{self, Shade};
use crate::video::Framebuffer;

const HEADING_ROW: usize = 15;
const FIRST_ROW: usize = 17;
const NAME_LEFT: usize = PANEL_LEFT + 2 * CODE_STEP + CELL_WIDTH;
const DETAIL_LEFT: usize = NAME_LEFT + 10 * CELL_WIDTH;
const JUMP_TO: &[u8] = b"Jump to ";

fn last_address(rows: usize) -> usize {
    rows.saturating_sub(1) * INSTRUCTION_BYTES
}

/// Draws the codes, for a program of `rows`.
pub fn draw_codes(framebuffer: &Framebuffer, open: Open, rows: usize) {
    put(framebuffer, PANEL_LEFT, HEADING_ROW, b"Go further", ACCENT);
    for (line, (twice, place)) in FURTHER.into_iter().enumerate() {
        let row = FIRST_ROW + line;
        let faded = open.first.is_some_and(|first| first != twice);
        let top = row_top(row) + (ROW_HEIGHT - button_pictures::PIXELS) / 2;
        for step in 0..2 {
            button_pictures::draw(framebuffer, PANEL_LEFT + step * CODE_STEP, top, BUTTONS[twice], if faded { Shade::Faded } else { Shade::Full });
        }
        let mut detail = Text::<32>::new();
        let name: &[u8] = match place {
            // Rows have theirs beside them.
            Place::Line(_) => continue,
            Place::Start => {
                let _ = write!(detail, "{:04x}", 0);
                b"start"
            }
            Place::End => {
                let _ = write!(detail, "{:04x}", last_address(rows));
                b"end"
            }
            Place::Address => {
                let _ = detail.write_str("any address, in hex");
                b"jump to"
            }
        };
        put(framebuffer, NAME_LEFT, row, name, if faded { FADED } else { TEXT_COLOR });
        put(framebuffer, DETAIL_LEFT, row, detail.as_bytes(), if faded { FADED } else { DIM });
    }
}

/// Draws the address so far, for a program of `rows`.
pub fn draw_address(framebuffer: &Framebuffer, number: &Number, rows: usize) {
    put(framebuffer, PANEL_LEFT, FIRST_PROGRAM_ROW, JUMP_TO, ACCENT);
    let mut address = Text::<16>::new();
    let _ = number.write(&mut address);
    put(framebuffer, PANEL_LEFT + JUMP_TO.len() * CELL_WIDTH, FIRST_PROGRAM_ROW, address.as_bytes(), if number.fits() { ACCENT } else { BAD });
    let mut range = Text::<40>::new();
    let _ = write!(range, "this program is 0000 to {:04x}", last_address(rows));
    put(framebuffer, PANEL_LEFT, FIRST_PROGRAM_ROW + 1, range.as_bytes(), DIM);
}
