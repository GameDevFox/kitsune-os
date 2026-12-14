//! The memory viewer, "The memory viewer" in `docs/vision.md`: the Den program's bytes, in
//! rows, with the settings along the top. `memview` decides what actions do and where things
//! go; this reads the bytes, draws them, and redraws when they or anything else change.

mod bar;
mod places;
mod rows;
mod source;

pub use source::{kernel, kernel_landmarks};

use actions::codes::{Offers, Open};
use actions::system::{held, Trigger};
use gip::Button;
use memview::layout::Geometry;
use memview::viewer::{Landmark, Outcome, Viewer};
use memview::snapshot::{Snapshot, Writes};
use memview::Config;
use source::Source;

use super::Next;
use crate::input::{self, Action};
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};
use actions::device::ByDevice;
use super::about::same;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"The Pi's memory, right now. Look, and change it if you dare.");

/// The console's font, 16x30, as a grid of character cells.
const CELL_WIDTH: usize = 16;
const ROW_HEIGHT: usize = 30;
/// Rows of bytes on the screen, between the settings and headers above and the entry and help
/// lines below.
const DATA_ROWS: usize = 26;
/// Cells across for the bytes: the screen's 120, less a margin each side and the labels'.
const DATA_COLUMNS: usize = 110;
const GEOMETRY: Geometry = Geometry { columns: DATA_COLUMNS, rows: DATA_ROWS };
/// Bytes on the screen at the most: one cell each, with no grouping.
const MOST_SHOWN: usize = DATA_ROWS * DATA_COLUMNS;

const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF80_8080;
const ACCENT: Color = 0xFFFB_923C;
/// A number that can't be used, as an address past the range.
const BAD: Color = 0xFFF0_4040;

pub struct MemoryViewer {
    viewer: Viewer,
    memory: Source,
    /// The bytes on the screen as last read, row by row from the first shown.
    shown: Snapshot<MOST_SHOWN>,
    /// The trigger whose codes are drawn.
    codes: Option<Open>,
}

/// Around a panel's contents, and its edge.
const PANEL_MARGIN: usize = 24;
const PANEL_EDGE: usize = 2;
const PANEL: Color = 0xFF1A_1A1A;
const PANEL_EDGE_COLOR: Color = 0xFF50_5050;

/// A panel over the bytes for contents `width` by `height` from `left` and `top`, so what's
/// drawn on it can be seen.
fn panel(framebuffer: &Framebuffer, left: usize, top: usize, width: usize, height: usize) {
    let (left, top) = (left - PANEL_MARGIN, top - PANEL_MARGIN);
    let (width, height) = (width + 2 * PANEL_MARGIN, height + 2 * PANEL_MARGIN);
    framebuffer.fill_rect(left, top, width, height, PANEL_EDGE_COLOR);
    framebuffer.fill_rect(left + PANEL_EDGE, top + PANEL_EDGE, width - 2 * PANEL_EDGE, height - 2 * PANEL_EDGE, PANEL);
}

fn put(framebuffer: &Framebuffer, left: usize, row: usize, text: &[u8], color: Color) {
    text::draw_scaled(framebuffer, left, row * ROW_HEIGHT, 1, text, color);
}

impl MemoryViewer {
    /// Shows memory as `config` says, with `landmarks` the places Left Left lists.
    pub fn show(framebuffer: &Framebuffer, config: Config, landmarks: &[Landmark]) -> Self {
        let mut viewer = Self { viewer: Viewer::new(config, GEOMETRY).with_landmarks(landmarks), memory: Source::for_config(&config), shown: Snapshot::new(), codes: None };
        viewer.read(false);
        viewer.draw(framebuffer);
        viewer
    }

    pub fn offers(&self) -> Offers {
        self.viewer.offers()
    }

    /// Takes in the bytes on the screen, reading those new to it, or all of them `again`,
    /// returning whether any changed.
    fn read(&mut self, again: bool) -> bool {
        let layout = self.viewer.layout();
        let first = layout.row_address(self.viewer.top());
        let count = self.viewer.showing() * layout.bytes;
        self.shown.update(first, count, layout.range.end, again, &self.memory)
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) -> Next {
        let mut changed = false;
        let mut refresh = false;
        for &action in actions {
            let mut memory = Writes { memory: &mut self.memory, snapshot: &mut self.shown };
            match self.viewer.act(action, &mut memory) {
                Outcome::Unchanged => {}
                Outcome::Changed => changed = true,
                Outcome::Refresh => refresh = true,
                Outcome::Leave => return Next::Pop,
            }
        }
        let pad = input::pad();
        let [left, right] = [Trigger::Left, Trigger::Right].map(|trigger| pad.is_some_and(|pad| held(&pad, trigger)));
        changed |= self.viewer.triggers_held(left, right);
        let codes = self.viewer.codes_shown(input::codes(), left, right);
        changed |= codes != self.codes;
        self.codes = codes;
        let entering = self.viewer.offers().digits == actions::digits::Digits::Open;
        // X is a digit while a number's entered.
        let refresh_held = !entering && pad.is_some_and(|pad| pad.buttons.held(Button::X));
        // Only live, X held or a refresh reads what's already showing; what comes onto the
        // screen is read as it does.
        let again = refresh || self.viewer.live(refresh_held);
        if changed || again {
            changed |= self.read(again) || refresh;
        }
        if changed {
            self.draw(framebuffer);
        }
        Next::Stay
    }

    /// Draws the instructions afresh, for the device last used.
    pub fn change_device(&self, framebuffer: &Framebuffer) {
        self.draw(framebuffer);
    }

    /// A page command goes on to the Playground, as from the editor.
    pub fn command(&self) -> Next {
        Next::Push(super::Which::Playground)
    }

    fn draw(&self, framebuffer: &Framebuffer) {
        framebuffer.fill(BLACK);
        bar::draw(framebuffer, &self.viewer, self.codes);
        rows::draw(framebuffer, &self.viewer, self.shown.bytes(), self.codes);
        places::draw(framebuffer, &self.viewer, self.codes);
        bar::draw_entry(framebuffer, &self.viewer);
        bar::draw_help(framebuffer, &self.viewer, self.codes);
    }
}
