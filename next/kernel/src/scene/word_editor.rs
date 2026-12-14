//! The word editor, on one document, as "The word editor" in `docs/vision.md` describes.
//! Moving mode, `document::moving`, is the base: a word is selected, and the D-pad and LT's
//! codes move it. A, X and Y open word entry, the lesson's typing below the document, to
//! put a word after, before or in place of the selected one, a bar showing where. Picking
//! puts it there and stays in entry for the next, which goes after it, so a sentence is
//! word, pick, word, pick; LB with nothing typed erases the word before, and Menu goes back
//! to moving. In moving, LB deletes the selected word. Each change is saved at once. The document lives in RAM of its own, from `board`, as it's
//! too big for the stack.

use core::cell::UnsafeCell;

use actions::codes::{Offers, Open};
use actions::device::{ByDevice, Device};
use actions::system::{held, Trigger};
use actions::wild::WildShown;
use document::moving::{Entry, Moving, Outcome};
use document::{lay_out, Document, MAX_BYTES};
use editor::programs::Name;
use gip::Button;

use super::about::same;
use super::button_pictures;
use super::level::dictionary;
use super::level::typing::{self, Typed, Typing};
use super::wild_menu;

mod codes;
use super::Next;
use crate::input::{self, Action};
use crate::video::{Color, Framebuffer, BLACK};
use crate::{board, taiga, text, time};

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"The word editor: move to a word, then put words before or after it, or in its place.");

/// The console's font, 16x30, as a grid of character cells, as the Programs list lays it out.
const CELL_WIDTH: usize = 16;
const ROW_HEIGHT: usize = 30;
const LEFT: usize = 16;
/// From one button of a code to the next.
const CODE_STEP: usize = button_pictures::PIXELS + 4;
/// The words start past room for a line's code, two buttons, so holding LT moves nothing.
const TEXT_LEFT: usize = LEFT + 2 * CODE_STEP + CELL_WIDTH;
const TITLE_ROW: usize = 0;
const FIRST_ROW: usize = 2;
const HELP_ROW: usize = 35;
/// How many of the document's lines show, between the title and the help line, or above
/// word entry while it's open.
const ROWS: usize = HELP_ROW - FIRST_ROW - 1;
const ENTRY_ROWS: usize = typing::TOP / ROW_HEIGHT - FIRST_ROW;

const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF80_8080;
const ACCENT: Color = 0xFFFB_923C;
const BAD: Color = 0xFFF0_4040;
const SELECTED_BACKGROUND: Color = 0xFF3A_2410;
/// Where word entry puts the next word, in the gap between two.
const BAR_WIDTH: usize = 3;
const HELP_BACKGROUND: Color = 0xFF20_2020;

const HELP: ByDevice<&[u8]> = ByDevice {
    controller: b"{Pad} move   hold {LT} to jump   {A} after   {X} before   {Y} replaces   {LB} deletes   {RB} case   {B} back",
    keyboard: b"Arrows move   type a word after   Insert before   F2 replaces   Delete deletes   F3 case   Escape back",
};
const ENTRY_HELP: ByDevice<&[u8]> = ByDevice {
    controller: b"{Menu} back to moving   {LB} with nothing typed erases the word before   hold {RB}: every character",
    keyboard: b"Space puts it as typed   Enter lists the words   Backspace with nothing typed erases the word before   Escape back",
};
const TOO_BIG: &[u8] = b"This document is too big to open here, so it can't be changed.";

const _: () = assert!(core::mem::size_of::<Document>() <= board::DOCUMENT_BYTES);
const _: () = assert!(board::DOCUMENT_BASE.is_multiple_of(core::mem::align_of::<Document>()));

/// The document showing, in its own RAM.
fn document() -> &'static mut Document {
    // SAFETY: the memory is the document's alone, big and aligned enough, as checked above,
    // and any bytes are a `Document`. Only the main loop uses it, and no caller keeps this
    // across another call to it.
    unsafe { &mut *(board::DOCUMENT_BASE as *mut Document) }
}

struct Last(UnsafeCell<Option<Name>>);

// SAFETY: only the main loop uses this, on one core, and interrupt handlers never do.
unsafe impl Sync for Last {}

/// The document last opened, for the list to select it again.
static LAST: Last = Last(UnsafeCell::new(None));

pub fn last_opened() -> Option<Name> {
    // SAFETY: see `Last`.
    unsafe { *LAST.0.get() }
}

pub struct WordEditor {
    name: Name,
    /// Whether the file was too big to open, which leaves the document empty, and not to be
    /// saved over the file.
    too_big: bool,
    moving: Moving,
    /// Word entry, while it's open, and where its word goes.
    entry: Option<(Entry, Typing)>,
    /// LT's codes, as last drawn.
    codes: Option<Open>,
    /// Whether LB was held at the last frame, to see it pressed.
    deleting: bool,
    /// Whether RB was held at the last frame, to see it pressed.
    casing: bool,
    /// The wild menu, as last drawn over the document.
    wild: Option<WildShown>,
}

fn columns(framebuffer: &Framebuffer) -> usize {
    (framebuffer.width - TEXT_LEFT - LEFT) / CELL_WIDTH
}

impl WordEditor {
    /// Opens `name`, empty if there's no such file yet.
    pub fn show(framebuffer: &Framebuffer, name: Name) -> Self {
        // SAFETY: see `Last`.
        unsafe { *LAST.0.get() = Some(name) };
        let mut file = [0; MAX_BYTES];
        let document = document();
        let too_big = match taiga::read(name.file(), &mut file) {
            Some(length) => !document.read(&file[..length]),
            None => {
                document.clear();
                taiga::find(name.file()).is_some()
            }
        };
        if too_big {
            println!("Word editor: the document is too big to open.");
        }
        let moving = Moving::new(document, columns(framebuffer), ROWS);
        let mut editor = Self { name, too_big, moving, entry: None, codes: None, deleting: true, casing: true, wild: None };
        editor.draw(framebuffer);
        editor
    }

    pub fn offers(&self) -> Offers {
        match &self.entry {
            Some((_, typing)) => typing.offers(),
            None => self.moving.offers(document()),
        }
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) -> Next {
        if self.entry.is_some() {
            return self.entry_frame(framebuffer, actions);
        }
        let pad = input::pad();
        let left = pad.is_some_and(|pad| held(&pad, Trigger::Left));
        let lb = pad.is_some_and(|pad| pad.buttons.held(Button::LeftBumper));
        let mut changed = self.moving.triggers_held(left);
        let mut edited = false;
        if lb && !self.deleting && !self.too_big {
            edited |= self.moving.delete(document()) == Outcome::Edited;
        }
        self.deleting = lb;
        // RB cycles the selected word's case. Read from the pad, as LB is: the keyboard's
        // way is F3, `Action::ChangeCase`.
        let rb = pad.is_some_and(|pad| pad.buttons.held(Button::RightBumper));
        if rb && !self.casing && !self.too_big {
            edited |= self.moving.cycle_case(document()) == Outcome::Edited;
        }
        self.casing = rb;
        let keyboard = input::device() == Device::Keyboard;
        for &action in actions {
            match action {
                // A keyboard's Delete and Backspace delete, the user's design, where a
                // controller's X and B, the same actions, go before and back.
                Action::Delete | Action::Back if keyboard => {
                    edited |= !self.too_big && self.moving.delete(document()) == Outcome::Edited;
                    continue;
                }
                Action::ChangeCase => {
                    edited |= !self.too_big && self.moving.cycle_case(document()) == Outcome::Edited;
                    continue;
                }
                // Typing a letter starts a word after the selected one, with it: only a
                // keyboard types here.
                Action::Char(letter) if letter.is_ascii_graphic() && !self.too_big => {
                    self.open_entry(framebuffer, Entry::After, Some(action));
                    return Next::Stay;
                }
                _ => {}
            }
            match self.moving.act(document(), action) {
                Outcome::Unchanged => {}
                Outcome::Moved => changed = true,
                Outcome::Edited => edited = true,
                Outcome::Leave => return Next::Pop,
                Outcome::Enter(_) if self.too_big => {}
                Outcome::Enter(entry) => {
                    self.open_entry(framebuffer, entry, None);
                    return Next::Stay;
                }
            }
        }
        if edited {
            self.save();
        }
        // A second stage's codes show while LT's held, before the controller reopens them,
        // as the memory viewer's do.
        let codes = input::codes().or(self.moving.stage().filter(|_| left).map(|_| Open { trigger: Trigger::Left, first: None }));
        changed |= codes != self.codes;
        if changed || edited {
            self.draw(framebuffer);
        }
        Next::Stay
    }

    /// Opens word entry to put a word where `entry` says, with `first` pressed in it.
    fn open_entry(&mut self, framebuffer: &Framebuffer, entry: Entry, first: Option<Action>) {
        self.moving.resize(document(), ENTRY_ROWS);
        let mut typing = Typing::with_characters();
        if let Some(first) = first {
            typing.press(framebuffer, first);
        }
        self.entry = Some((entry, typing));
        self.draw(framebuffer);
    }

    /// Whether Leave, Escape or a tap of View, is the editor's own: in word entry, back to
    /// moving, rather than out of the editor.
    pub fn keeps_leave(&self) -> bool {
        self.entry.is_some()
    }

    fn entry_frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) -> Next {
        for &action in actions {
            let Some((entry, typing)) = &mut self.entry else { return Next::Stay };
            // A keyboard's `?` comes as LookUp, but it's typed here.
            let action = if action == Action::LookUp { Action::Char(b'?') } else { action };
            if matches!(action, Action::Run | Action::Leave) {
                self.close_entry(framebuffer);
                return Next::Stay;
            }
            if action == Action::Back && typing.is_blank() {
                let (outcome, next) = self.moving.erase_before(document(), *entry);
                *entry = next;
                if outcome == Outcome::Edited {
                    self.save();
                    self.draw(framebuffer);
                }
                continue;
            }
            if typing.press(framebuffer, action) == Typed::Picked {
                if self.moving.put(document(), *entry, typing.picked()) {
                    dictionary::remember(typing.picked());
                    self.save();
                } else {
                    println!("Word editor: no room for that word.");
                }
                // The next goes after it.
                self.entry = Some((Entry::After, Typing::with_characters()));
                self.draw(framebuffer);
            }
        }
        if let Some((_, typing)) = &mut self.entry {
            typing.frame(framebuffer);
        }
        // The wild menu, once RB's been held long enough not to be a tap: a controller's
        // alone, as a keyboard types every character itself.
        let now = time::uptime_microseconds();
        let wild = input::wild().filter(|shown| now.saturating_sub(shown.since) >= wild_menu::SHOW_AFTER_MICROSECONDS);
        if wild != self.wild {
            self.wild = wild;
            match wild {
                Some(shown) => wild_menu::draw(framebuffer, shown, wild_menu::WIDE, framebuffer.width, false),
                None => self.draw(framebuffer),
            }
        }
        Next::Stay
    }

    fn close_entry(&mut self, framebuffer: &Framebuffer) {
        self.entry = None;
        // A bumper still held from entry acts once it's let go and pressed again.
        (self.deleting, self.casing) = (true, true);
        self.moving.resize(document(), ROWS);
        self.draw(framebuffer);
    }

    /// Writes the document to its file, unless it was too big to open, which would lose it.
    fn save(&self) {
        if self.too_big {
            return;
        }
        let mut file = [0; MAX_BYTES];
        let Some(length) = document().write(&mut file) else {
            println!("Word editor: the document is too long to save.");
            return;
        };
        if let Err(error) = taiga::save(self.name.file(), &file[..length]) {
            println!("Word editor: couldn't save: {error:?}");
        }
    }

    pub fn draw(&mut self, framebuffer: &Framebuffer) {
        let left = input::pad().is_some_and(|pad| held(&pad, Trigger::Left));
        self.codes = input::codes().or(self.moving.stage().filter(|_| left).map(|_| Open { trigger: Trigger::Left, first: None }));
        framebuffer.fill(BLACK);
        text::draw_scaled(framebuffer, LEFT, TITLE_ROW * ROW_HEIGHT, 1, self.name.shown(), ACCENT);
        if self.too_big {
            text::draw_scaled(framebuffer, LEFT, FIRST_ROW * ROW_HEIGHT, 1, TOO_BIG, BAD);
        }
        self.draw_words(framebuffer);
        if let Some(open) = self.codes.filter(|open| open.trigger == Trigger::Left && self.entry.is_none()) {
            self.draw_codes(framebuffer, open);
        }
        framebuffer.fill_rect(0, HELP_ROW * ROW_HEIGHT, framebuffer.width, ROW_HEIGHT, HELP_BACKGROUND);
        let help = if self.entry.is_some() { ENTRY_HELP } else { HELP };
        super::hint::draw(framebuffer, LEFT, HELP_ROW * ROW_HEIGHT, help.get(input::device()), DIM);
        if let Some((_, typing)) = &mut self.entry {
            typing.draw(framebuffer);
        }
        if let Some(shown) = self.wild {
            wild_menu::draw(framebuffer, shown, wild_menu::WIDE, framebuffer.width, false);
        }
    }

    fn rows(&self) -> usize {
        if self.entry.is_some() { ENTRY_ROWS } else { ROWS }
    }

    fn draw_words(&self, framebuffer: &Framebuffer) {
        let document = document();
        let (top, selected) = (self.moving.top(), self.moving.selected(document));
        let shown = top..top + self.rows();
        // The selected word's first and last letters' places, for the bar.
        let (mut first, mut last) = (None, None);
        lay_out(document, columns(framebuffer), |cell| {
            if !shown.contains(&cell.line) {
                return;
            }
            let (left, row_top) = (TEXT_LEFT + cell.column * CELL_WIDTH, (FIRST_ROW + cell.line - top) * ROW_HEIGHT);
            let color = if Some(cell.piece) == selected {
                framebuffer.fill_rect(left, row_top, CELL_WIDTH, ROW_HEIGHT, SELECTED_BACKGROUND);
                first = first.or(Some((left, row_top)));
                last = Some((left + CELL_WIDTH, row_top));
                ACCENT
            } else {
                TEXT_COLOR
            };
            text::draw_scaled(framebuffer, left, row_top, 1, &[cell.byte], color);
        });
        // Where word entry puts the next word: half a space after the selected word, or
        // before it; nowhere, in place of it, as it's highlighted; at the start, with none.
        let bar = match (self.entry.as_ref().map(|(entry, _)| *entry), selected) {
            (Some(_), None) => Some((TEXT_LEFT, FIRST_ROW * ROW_HEIGHT)),
            (Some(Entry::After), Some(_)) => last.map(|(left, row_top)| (left + CELL_WIDTH / 2, row_top)),
            (Some(Entry::Before), Some(_)) => first.map(|(left, row_top)| (left.saturating_sub(CELL_WIDTH / 2), row_top)),
            _ => None,
        };
        if let Some((left, row_top)) = bar {
            framebuffer.fill_rect(left.saturating_sub(BAR_WIDTH / 2), row_top, BAR_WIDTH, ROW_HEIGHT, ACCENT);
        }
    }
}
