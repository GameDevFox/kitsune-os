//! The list of levels and lessons, which opens one. Left of each title are two icons, from
//! `level_icons`: how far the learner's got with it, then whether it's a lesson or has code;
//! then its number, as 2-3, and on the right, the other sets it counts toward. A world a
//! page, so at most eight, one for each code of one button, so select mode reaches any on
//! the page; Left and Right, or the right stick, turn the page. It opens from the worlds,
//! `worlds_menu`, at the one chosen there. Holding the system button
//! shows a legend of the icons, from `levels_legend`. See "Worlds, numbered as Mario's are"
//! in `docs/vision.md`.

use core::fmt::Write;
use core::sync::atomic::{AtomicUsize, Ordering};

use actions::codes::{Codes, Offers, BUTTONS};
use actions::device::ByDevice;
use editor::Text;
use levels::worlds::{self, WORLDS};
use levels::LEVELS;

use super::button_pictures::{self, Shade};
use super::{level, level_icons, Next, Which};
use crate::input::{self, Action};
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};
use super::about::same;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"Levels to code, and lessons with no code at all. Pick one!");

/// Aki's explanation of this scene, at length: see `about.rs`.
pub const EXPLAINED: &[u8] = b"Lessons need no code: I explain a little, then ask you about it, a different question every time.\n\nEach level teaches one instruction. I'll tell you what we're after, then you write a program to do it, and run it to check.\n\nIf it doesn't work, I'll show you a case that went wrong, and you can step through it to see why.\n\nTry as many times as you like. Nobody's counting!";

const WORLD: &str = "World";
const TITLE_SCALE: usize = 3;
const TITLE_TOP: usize = 60;
const ITEM_SCALE: usize = 2;
const ITEM_LEFT: usize = 240;
/// A level's number, as "10-3 ", then its title: room for worlds up to 99.
const NUMBER_COLUMNS: usize = 5;
const NUMBER_BYTES: usize = 8;
const COLUMN_WIDTH: usize = 16 * ITEM_SCALE;
const TITLE_LEFT: usize = ITEM_LEFT + NUMBER_COLUMNS * COLUMN_WIDTH;
/// The world's name after "World 10" in its title's larger text, and a column's gap.
const WORLD_NAME_LEFT: usize = ITEM_LEFT + (WORLD.len() + 4) * 16 * TITLE_SCALE;
/// The other sets' tiles, right of the longest title, `levels::TITLE_COLUMNS` from
/// `TITLE_LEFT`.
const SETS_LEFT: usize = 1300;
const _: () = assert!(TITLE_LEFT + levels::TITLE_COLUMNS * COLUMN_WIDTH <= SETS_LEFT, "the sets clear every title");
const SET_SPACING: usize = 68;
const FIRST_ITEM_TOP: usize = 220;
const ITEM_SPACING: usize = 90;
/// Before the chosen one, left of its icons.
const POINTER: &[u8] = b">";
const POINTER_LEFT: usize = 40;
/// A code's picture, in the pointer's place.
const CODE_LEFT: usize = 42;
/// The icons left of each title: how far the learner's got, then what kind it is, the
/// user's layout from mock-ups, 2026-12-12.
const STATUS_LEFT: usize = 90;
const KIND_LEFT: usize = 162;
/// The font's height, to centre a code on its title.
const GLYPH_HEIGHT: usize = 30;
/// Levels to a page: one for each code of one button.
const PER_PAGE: usize = BUTTONS.len();
/// A world a page.
const PAGES: usize = WORLDS.len();
const fn worlds_fit() -> bool {
    let mut world = 0;
    while world < WORLDS.len() {
        if WORLDS[world].count > PER_PAGE {
            return false;
        }
        world += 1;
    }
    true
}
const _: () = assert!(worlds_fit(), "a world has more levels than a page has codes");
/// "1/2", right of the title, when there's more than one page.
const PAGE_MARK_LEFT: usize = 1660;
const PAGE_MARK_BYTES: usize = 8;
const HELP_LEFT: usize = 16;
const HELP_TOP: usize = 1050;
const HELP_BACKGROUND: Color = 0xFF20_2020;
const HELP_HEIGHT: usize = 30;

const ITEM_COLOR: Color = 0xFFE0_E0E0;
const NUMBER_COLOR: Color = 0xFF8C_8C96;
const CHOSEN_COLOR: Color = 0xFFFB_923C;
const TEXT_COLOR: Color = 0xFFE0_E0E0;

const HELP: ByDevice<&[u8]> = ByDevice {
    controller: b"{Up}{Down} choose   {Left}{Right} world   hold {LT} to jump   {A} opens it   {B} back   hold {View}: what the icons mean",
    keyboard: b"Up/Down choose   Left/Right world   Enter opens it   Backspace back   hold Esc: what the icons mean",
};

/// The level last chosen, while the list isn't showing.
static CHOSEN: AtomicUsize = AtomicUsize::new(0);

/// The world the level last chosen is in, for the worlds menu.
pub fn chosen_world() -> usize {
    worlds::placed(CHOSEN.load(Ordering::Relaxed)).0
}

/// Opens the list at `world`: at the level last chosen, if that's there, or its first.
pub fn choose_world(world: usize) {
    if chosen_world() != world {
        CHOSEN.store(worlds::levels_of(world).start, Ordering::Relaxed);
    }
}

pub struct LevelsList {
    chosen: usize,
    /// Whether select mode's codes are showing, as last drawn.
    codes_shown: bool,
}

impl LevelsList {
    pub fn show(framebuffer: &Framebuffer) -> Self {
        let mut list = Self { chosen: CHOSEN.load(Ordering::Relaxed).min(LEVELS.len() - 1), codes_shown: false };
        list.draw(framebuffer);
        list
    }

    /// The world showing, as its place in `WORLDS`.
    fn page(&self) -> usize {
        worlds::placed(self.chosen).0
    }

    /// The levels on the page showing, by their place in `LEVELS`.
    fn on_page(&self) -> core::ops::Range<usize> {
        worlds::levels_of(self.page())
    }

    /// A code for each level on the page showing.
    pub fn offers(&self) -> Offers {
        Offers { left: Codes::One(self.on_page().len()), ..Offers::NONE }
    }

    /// The same place in the world `by` worlds on, or its last level, if it's shorter.
    fn turned(&self, by: isize) -> usize {
        let (world, at) = worlds::placed(self.chosen);
        let levels = worlds::levels_of(world.saturating_add_signed(by).min(PAGES - 1));
        (levels.start + at).min(levels.end - 1)
    }

    pub fn draw(&mut self, framebuffer: &Framebuffer) {
        self.codes_shown = input::codes().is_some();
        self.draw_all(framebuffer);
    }

    /// Draws it all again, as after the legend covered it.
    pub fn draw_all(&self, framebuffer: &Framebuffer) {
        framebuffer.fill(BLACK);
        let world = &WORLDS[self.page()];
        let title_height = GLYPH_HEIGHT * TITLE_SCALE;
        level_icons::draw_set(framebuffer, KIND_LEFT, TITLE_TOP + (title_height - level_icons::PIXELS) / 2, world.set);
        let mut title = Text::<NUMBER_BYTES>::new();
        let _ = write!(title, "{WORLD} {}", self.page() + 1);
        text::draw_scaled(framebuffer, ITEM_LEFT, TITLE_TOP, TITLE_SCALE, title.as_bytes(), CHOSEN_COLOR);
        let name_top = TITLE_TOP + (title_height - GLYPH_HEIGHT * ITEM_SCALE) / 2;
        text::draw_scaled(framebuffer, WORLD_NAME_LEFT, name_top, ITEM_SCALE, world.set.name().as_bytes(), ITEM_COLOR);
        if PAGES > 1 {
            let mut mark = Text::<PAGE_MARK_BYTES>::new();
            let _ = write!(mark, "{}/{}", self.page() + 1, PAGES);
            text::draw_scaled(framebuffer, PAGE_MARK_LEFT, TITLE_TOP, ITEM_SCALE, mark.as_bytes(), ITEM_COLOR);
        }
        for (row, index) in self.on_page().enumerate() {
            let level = &LEVELS[index];
            let top = FIRST_ITEM_TOP + row * ITEM_SPACING;
            let chosen = index == self.chosen;
            if self.codes_shown {
                let middle = top + (GLYPH_HEIGHT * ITEM_SCALE - button_pictures::PIXELS) / 2;
                button_pictures::draw(framebuffer, CODE_LEFT, middle, BUTTONS[row], Shade::Full);
            } else if chosen {
                text::draw_scaled(framebuffer, POINTER_LEFT, top, ITEM_SCALE, POINTER, CHOSEN_COLOR);
            }
            let icon_top = top + (GLYPH_HEIGHT * ITEM_SCALE - level_icons::PIXELS) / 2;
            level_icons::draw_status(framebuffer, STATUS_LEFT, icon_top, level::status(index));
            level_icons::draw_kind(framebuffer, KIND_LEFT, icon_top, level_icons::kind(level));
            let mut number = Text::<NUMBER_BYTES>::new();
            let _ = write!(number, "{}-{}", self.page() + 1, row + 1);
            text::draw_scaled(framebuffer, ITEM_LEFT, top, ITEM_SCALE, number.as_bytes(), NUMBER_COLOR);
            text::draw_scaled(framebuffer, TITLE_LEFT, top, ITEM_SCALE, level.title().as_bytes(), if chosen { CHOSEN_COLOR } else { ITEM_COLOR });
            for (place, &set) in worlds::also(index).iter().enumerate() {
                level_icons::draw_set(framebuffer, SETS_LEFT + place * SET_SPACING, icon_top, set);
            }
        }
        framebuffer.fill_rect(0, HELP_TOP, framebuffer.width, HELP_HEIGHT, HELP_BACKGROUND);
        super::hint::draw(framebuffer, HELP_LEFT, HELP_TOP, HELP.get(input::device()), TEXT_COLOR);
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) -> Next {
        let before = self.chosen;
        for action in actions {
            match *action {
                Action::Up => self.chosen = (self.chosen + LEVELS.len() - 1) % LEVELS.len(),
                Action::Down => self.chosen = (self.chosen + 1) % LEVELS.len(),
                Action::Left | Action::PageUp => self.chosen = self.turned(-1),
                Action::Right | Action::PageDown => self.chosen = self.turned(1),
                Action::Confirm => return self.open(),
                // A level's code opens it, as the Menu's items do.
                Action::Trigger(code) if usize::from(code) < self.on_page().len() => {
                    self.chosen = self.on_page().start + usize::from(code);
                    CHOSEN.store(self.chosen, Ordering::Relaxed);
                    return self.open();
                }
                Action::Back => return Next::Pop,
                _ => {}
            }
        }
        let codes = input::codes().is_some();
        if self.chosen != before || codes != self.codes_shown {
            CHOSEN.store(self.chosen, Ordering::Relaxed);
            self.draw(framebuffer);
        }
        Next::Stay
    }

    fn open(&self) -> Next {
        level::from_the_start();
        Next::Push(Which::Level(self.chosen))
    }

    /// A page command goes on to the Playground, as at the Menu.
    pub fn command(&self) -> Next {
        Next::Push(Which::Playground)
    }
}
