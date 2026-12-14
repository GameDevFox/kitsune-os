//! The worlds, the Levels' first page, the user's idea of 2026-12-13: a row a world, its set's
//! tile, number and name, and how many of its levels are done. Choosing one opens the list of
//! its levels, `levels_list`, which B comes back from. The world chosen follows the level last
//! chosen there.

use core::fmt::Write;

use actions::codes::{Codes, Offers, BUTTONS};
use actions::device::ByDevice;
use editor::Text;
use levels::progress::Status;
use levels::worlds::{self, WORLDS};

use super::about::same;
use super::button_pictures::{self, Shade};
use super::{level, level_icons, levels_list, Next, Which};
use crate::input::{self, Action};
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};

/// What this scene is for, in the system button's panel.
pub const ABOUT: ByDevice<&[u8]> = same(b"Worlds of levels, a few on one idea each. Pick one!");

const TITLE: &[u8] = b"Levels";
const WORLD: &str = "World";
const TITLE_SCALE: usize = 3;
const TITLE_TOP: usize = 60;
const ITEM_SCALE: usize = 2;
const FIRST_ITEM_TOP: usize = 220;
// Ten worlds fit above the help line; more will need scrolling.
const ITEM_SPACING: usize = 80;
/// The font's height, to centre things on a row.
const GLYPH_HEIGHT: usize = 30;
const COLUMN_WIDTH: usize = 16 * ITEM_SCALE;
const POINTER: &[u8] = b">";
const POINTER_LEFT: usize = 40;
/// A code's picture, in the pointer's place.
const CODE_LEFT: usize = 42;
/// As the levels list's columns: the tile where its progress icons start.
const TILE_LEFT: usize = 90;
const NUMBER_LEFT: usize = 170;
/// "World 10" and a gap.
const NAME_LEFT: usize = NUMBER_LEFT + (WORLD.len() + 4) * COLUMN_WIDTH;
/// "3/6": done, of how many, with a star once all are.
const STAR_LEFT: usize = 1220;
const DONE_LEFT: usize = 1300;
const LINE_BYTES: usize = 16;
const HELP_LEFT: usize = 16;
const HELP_TOP: usize = 1050;
const HELP_BACKGROUND: Color = 0xFF20_2020;
const HELP_HEIGHT: usize = 30;

const ITEM_COLOR: Color = 0xFFE0_E0E0;
const CHOSEN_COLOR: Color = 0xFFFB_923C;
const DONE_COLOR: Color = 0xFF8C_8C96;

const HELP: ByDevice<&[u8]> = ByDevice { controller: b"{Up}{Down} choose   {A} opens it   {B} back", keyboard: b"Up/Down choose   Enter opens it   Backspace back" };

/// Worlds with a code of their own: the first, as many as there are buttons. The rest are
/// reached by moving.
const WITH_CODES: usize = if WORLDS.len() < BUTTONS.len() { WORLDS.len() } else { BUTTONS.len() };

/// How many of a world's levels are passed or known.
fn done(world: usize) -> usize {
    worlds::levels_of(world).filter(|&place| level::status(place) != Status::New).count()
}

pub struct WorldsMenu {
    chosen: usize,
    codes_shown: bool,
}

impl WorldsMenu {
    pub fn show(framebuffer: &Framebuffer) -> Self {
        let mut menu = Self { chosen: levels_list::chosen_world(), codes_shown: false };
        menu.draw(framebuffer);
        menu
    }

    pub fn offers(&self) -> Offers {
        Offers { left: Codes::One(WITH_CODES), ..Offers::NONE }
    }

    pub fn draw(&mut self, framebuffer: &Framebuffer) {
        self.codes_shown = input::codes().is_some();
        framebuffer.fill(BLACK);
        text::draw_scaled(framebuffer, NUMBER_LEFT, TITLE_TOP, TITLE_SCALE, TITLE, CHOSEN_COLOR);
        for (row, world) in WORLDS.iter().enumerate() {
            let top = FIRST_ITEM_TOP + row * ITEM_SPACING;
            let chosen = row == self.chosen;
            let color = if chosen { CHOSEN_COLOR } else { ITEM_COLOR };
            if self.codes_shown && row < WITH_CODES {
                let middle = top + (GLYPH_HEIGHT * ITEM_SCALE - button_pictures::PIXELS) / 2;
                button_pictures::draw(framebuffer, CODE_LEFT, middle, BUTTONS[row], Shade::Full);
            } else if chosen {
                text::draw_scaled(framebuffer, POINTER_LEFT, top, ITEM_SCALE, POINTER, CHOSEN_COLOR);
            }
            let icon_top = top + (GLYPH_HEIGHT * ITEM_SCALE - level_icons::PIXELS) / 2;
            level_icons::draw_set(framebuffer, TILE_LEFT, icon_top, world.set);
            let mut number = Text::<LINE_BYTES>::new();
            let _ = write!(number, "{WORLD} {}", row + 1);
            text::draw_scaled(framebuffer, NUMBER_LEFT, top, ITEM_SCALE, number.as_bytes(), color);
            text::draw_scaled(framebuffer, NAME_LEFT, top, ITEM_SCALE, world.set.name().as_bytes(), color);
            let done = done(row);
            if done == world.count {
                level_icons::draw_status(framebuffer, STAR_LEFT, icon_top, Status::Passed);
            }
            let mut count = Text::<LINE_BYTES>::new();
            let _ = write!(count, "{done}/{}", world.count);
            text::draw_scaled(framebuffer, DONE_LEFT, top, ITEM_SCALE, count.as_bytes(), DONE_COLOR);
        }
        framebuffer.fill_rect(0, HELP_TOP, framebuffer.width, HELP_HEIGHT, HELP_BACKGROUND);
        super::hint::draw(framebuffer, HELP_LEFT, HELP_TOP, HELP.get(input::device()), ITEM_COLOR);
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) -> Next {
        let before = self.chosen;
        for action in actions {
            match *action {
                Action::Up => self.chosen = (self.chosen + WORLDS.len() - 1) % WORLDS.len(),
                Action::Down => self.chosen = (self.chosen + 1) % WORLDS.len(),
                Action::Confirm => return self.open(),
                Action::Trigger(code) if usize::from(code) < WITH_CODES => {
                    self.chosen = usize::from(code);
                    return self.open();
                }
                Action::Back => return Next::Pop,
                _ => {}
            }
        }
        if self.chosen != before || input::codes().is_some() != self.codes_shown {
            self.draw(framebuffer);
        }
        Next::Stay
    }

    fn open(&self) -> Next {
        levels_list::choose_world(self.chosen);
        Next::Push(Which::Levels)
    }

    /// A page command goes on to the Playground, as at the Menu.
    pub fn command(&self) -> Next {
        Next::Push(Which::Playground)
    }
}
