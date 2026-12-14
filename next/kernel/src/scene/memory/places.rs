//! The places Left Left lists, on a panel over the bytes while LT's still held: each one's
//! code, then its name and address. See `memview::viewer::Landmark`.

use core::fmt::Write;

use actions::codes::{Open, BUTTONS};
use actions::system::Trigger;
use editor::Text;
use memview::viewer::{Stage, Viewer};

use super::{panel, ACCENT, PANEL_MARGIN, CELL_WIDTH, DIM, ROW_HEIGHT, TEXT_COLOR};
use crate::scene::button_pictures::{self, Shade};
use crate::video::Framebuffer;

/// The panel's place over the bytes, and its width.
const PANEL_LEFT: usize = 320;
const PANEL_TOP_ROW: usize = 4;
const PANEL_WIDTH: usize = 1200;
/// The list's contents, inside the panel's margin.
const LIST_LEFT: usize = PANEL_LEFT + PANEL_MARGIN;
const LIST_TOP: usize = PANEL_TOP_ROW * ROW_HEIGHT + PANEL_MARGIN;
const LIST_WIDTH: usize = PANEL_WIDTH - 2 * PANEL_MARGIN;
/// From one place to the next, a little more than a row, so the pictures have room.
const LINE_HEIGHT: usize = 40;
/// From one button of a code to the next, and from the code to the name.
const CODE_STEP: usize = button_pictures::PIXELS + 4;
const NAME_LEFT: usize = 2 * CODE_STEP + 12;
/// Room for the longest name, then the address.
const ADDRESS_LEFT: usize = NAME_LEFT + 46 * CELL_WIDTH;

pub fn draw(framebuffer: &Framebuffer, viewer: &Viewer, codes: Option<Open>) {
    if viewer.stage() != Stage::Places {
        return;
    }
    let landmarks = viewer.landmarks();
    panel(framebuffer, LIST_LEFT, LIST_TOP, LIST_WIDTH, (landmarks.len() + 1) * LINE_HEIGHT);
    let (left, top) = (LIST_LEFT, LIST_TOP);
    crate::text::draw_scaled(framebuffer, left, top, 1, b"Go to a place", ACCENT);
    let open = codes.filter(|open| open.trigger == Trigger::Left);
    // One button each for as many as there are buttons, as the byte codes are, else two.
    let stacked = landmarks.len() > BUTTONS.len();
    for (index, landmark) in landmarks.iter().enumerate() {
        let line_top = top + (index + 1) * LINE_HEIGHT;
        let picture_top = line_top + (ROW_HEIGHT - button_pictures::PIXELS) / 2;
        let buttons = if stacked { [Some(index / BUTTONS.len()), Some(index % BUTTONS.len())] } else { [Some(index), None] };
        let faded = stacked && open.and_then(|open| open.first).is_some_and(|first| first != index / BUTTONS.len());
        for (step, place) in buttons.into_iter().enumerate() {
            let Some(place) = place.filter(|_| open.is_some()) else { continue };
            button_pictures::draw(framebuffer, left + step * CODE_STEP, picture_top, BUTTONS[place], if faded { Shade::Faded } else { Shade::Full });
        }
        crate::text::draw_scaled(framebuffer, left + NAME_LEFT, line_top, 1, landmark.name.as_bytes(), TEXT_COLOR);
        let mut address = Text::<20>::new();
        let _ = write!(address, "{:#x}", landmark.address);
        crate::text::draw_scaled(framebuffer, left + ADDRESS_LEFT, line_top, 1, address.as_bytes(), DIM);
    }
}
