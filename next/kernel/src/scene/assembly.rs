//! The assembly editor's screen, as "Its screen" in `docs/vision.md` lays it out: the
//! program down the left, the selected instruction up close on the right, its 32 bits as
//! boxes coloured by field, and a line of the keys that work along the bottom. The
//! `editor` crate decides what keys do; this only draws it, whole, after each change.
//!
//! The program is the TaigaFS file the Programs list opened it with, or an example, loaded when
//! the editor is shown, and saved whenever it's hidden, if it changed: an example as a copy,
//! as `file.rs` explains.

mod catalogue_view;
mod file;
mod help;
mod instruction_view;
mod level_mode;
mod list_view;
mod places_view;
mod run;
mod table_view;
mod wheel_view;

use core::fmt::Write;

use actions::codes::{Offers, Open};
use actions::digits::Digits;
use actions::system::{held, Trigger};
use editor::branch;
use editor::catalogue::{self, Choice};
use editor::rows::{self, Place};
use editor::table::{self, Command, Entry};
use editor::wheel::{Step, Wheel};
use editor::source::Source;
use editor::{write_word, Editor, Mode, Outcome, Text};

use run::Run;

use super::button_pictures::{self, Shade};
use super::{digits_chart, Next, Which};
use crate::input::{self, Action};
use crate::den;
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};
use crate::scene::word_view::FIXED_BITS;

/// The console's font, 16x30, as a grid of character cells.
const CELL_WIDTH: usize = 16;
const ROW_HEIGHT: usize = 30;
const LEFT: usize = 16;
const TITLE_ROW: usize = 0;
const HEADINGS_ROW: usize = 1;
const FIRST_PROGRAM_ROW: usize = 2;
/// How many of the program's rows show at once, above the help line.
const VISIBLE_ROWS: usize = 32;
const _: () = assert!(VISIBLE_ROWS <= rows::MOST);
const HELP_ROW: usize = 35;
/// Columns of a program row: the pointer, the address, the text, then the hex.
const ADDRESS_COLUMN: usize = 1;
const TEXT_COLUMN: usize = 7;
const HEX_COLUMN: usize = 39;
/// From one button of a row's code to the next, the code showing in place of its address
/// while the left trigger's held.
const CODE_STEP: usize = button_pictures::PIXELS + 4;
/// Where the right panel starts, and its line down the middle.
const PANEL_LEFT: usize = 992;
const DIVIDER_X: usize = 960;
const DIVIDER_WIDTH: usize = 2;
/// The chart of hex digits, under the longest list of operands.
const DIGITS_ROW: usize = 15;
const LIST_ROW: usize = 4;
const LIST_ROWS: usize = 30;
/// Instructions are 4 bytes, so a row's address is 4 times its index.
const INSTRUCTION_BYTES: usize = 4;

const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF80_8080;
const ACCENT: Color = 0xFFFB_923C;
const BAD: Color = 0xFFF0_4040;
const SELECTED_BACKGROUND: Color = 0xFF3A_2410;
/// The selected line while it's being edited, brighter and outlined, the user's ask.
const EDITING_BACKGROUND: Color = 0xFF6A_3A12;
const EDITING_OUTLINE: usize = 2;
const HELP_BACKGROUND: Color = 0xFF20_2020;
/// What a code's first button has ruled out.
const FADED: Color = 0xFF40_4040;

pub use file::{back_at_list, forget, last_opened};
use actions::device::ByDevice;
use super::about::same;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"The editor: write a program an instruction at a time, then run it.");

/// Aki's explanation of this scene, at length: see `about.rs`.
pub const EXPLAINED: &[u8] = b"This is the editor, where you write programs for the Pi's processor, one instruction at a time.\n\nInsert an instruction, then change its operands. Some instructions come in more than one form: switch between them on the row above the operands.\n\nWhen you're ready, run it, and watch what it does to the registers. Not sure what an instruction does? Look it up, and its page will tell you.";

pub struct Assembly {
    /// Where the program came from, and where saving it goes.
    source: Source,
    editor: Editor,
    /// The program's first row on the screen.
    top: usize,
    /// Inserting with a controller's sticks, while its left bumper is held.
    wheel: Wheel,
    /// The trigger whose codes are drawn: the left one's on the rows, the right one's the table.
    codes: Option<Open>,
    /// Where the wheel's stick dots are drawn, while it shows.
    dots: wheel_view::Dots,
    /// The program running, or how it went, in place of the selected instruction.
    run: Option<Run>,
    /// Whether to show the program's memory once the run's over.
    then_memory: bool,
    /// The catalogue's page, while it's open in place of the table.
    catalogue: Option<usize>,
    /// The level whose program this is, if it's one's.
    level: Option<level_mode::LevelMode>,
    /// The registers the last run started with, to show which it changed.
    started_with: ::den::Registers,
}

fn row_top(row: usize) -> usize {
    row * ROW_HEIGHT
}

fn put(framebuffer: &Framebuffer, left: usize, row: usize, text: &[u8], color: Color) {
    text::draw_scaled(framebuffer, left, row_top(row), 1, text, color);
}

impl Assembly {
    pub fn show(framebuffer: &Framebuffer, source: Source) -> Self {
        let (source, editor, top) = file::open(source);
        let assembly = Self { source, editor, top, wheel: Wheel::new(), codes: None, dots: [None; 2], run: None, then_memory: false, catalogue: None, level: None, started_with: ::den::Registers::start(0) };
        assembly.draw(framebuffer);
        assembly
    }

    /// Saves the program, if it changed, and keeps the editor for next time. If it's running,
    /// it stops.
    pub fn hide(mut self) {
        den::stop();
        self.save();
        file::keep(self.source, self.editor, self.top);
    }

    /// The left trigger selects a row, and the right one inserts by the table.
    pub fn offers(&self) -> Offers {
        if matches!(self.run, Some(Run::Going | Run::Checking | Run::Paused { .. })) {
            return Offers::NONE;
        }
        let showing = self.editor.words().len().saturating_sub(self.top).min(VISIBLE_ROWS);
        let (right, follow_on) = match self.catalogue {
            // Its codes reopen after each page turned, while RT's still held.
            Some(page) => (catalogue::codes(page), Some(Trigger::Right)),
            None => (table::codes(), None),
        };
        Offers { left: rows::codes(showing), right, digits: self.editor.digits(), follow_on }
    }

    fn go_to(&mut self, place: Place) -> Outcome {
        match place {
            Place::Line(line) => self.editor.go_to(self.top + line),
            Place::Start => self.editor.go_to(0),
            Place::End => self.editor.go_to(self.editor.words().len().saturating_sub(1)),
            Place::Address => self.editor.jump(),
        }
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) -> Next {
        let mut changed = false;
        let run = self.run;
        let was_entering = self.editor.digits() == Digits::Open;
        for &action in actions {
            if self.run_act(action) {
                continue;
            }
            let outcome = match action {
                Action::Command(code) if self.catalogue.is_some() => self.choose_in_catalogue(code),
                Action::Command(code) => match table::entry(code) {
                    Some(Entry::Instruction(mnemonic)) => self.editor.insert_instruction(mnemonic),
                    Some(Entry::Command(Command::Catalogue)) => {
                        self.catalogue = Some(0);
                        Outcome::Changed
                    }
                    Some(Entry::Command(command)) => {
                        self.start(command == Command::StepThrough);
                        self.then_memory = command == Command::RunIntoMemory && self.run == Some(Run::Going);
                        Outcome::Changed
                    }
                    None => Outcome::Unchanged,
                },
                Action::Trigger(code) => rows::at(code).map_or(Outcome::Unchanged, |place| self.go_to(place)),
                action => self.editor.act(action),
            };
            match outcome {
                Outcome::Unchanged => {}
                Outcome::Changed => changed = true,
                Outcome::LookUp(mnemonic) => return Next::Push(Which::Reference(mnemonic)),
            }
        }
        let codes = self.codes_shown();
        changed |= codes != self.codes;
        self.codes = codes;
        let sticks = wheel_view::sticks();
        let entering = self.editor.digits() == Digits::Open;
        if was_entering || entering || matches!(self.run, Some(Run::Going | Run::Checking | Run::Paused { .. })) {
            // The bumpers erase and finish, and one held as the number closes still is. A
            // program can't be added to while it runs.
            self.wheel.keep_closed(sticks.open);
        }
        match self.wheel.step(sticks) {
            Step::Unchanged => {}
            Step::Changed => changed = true,
            Step::LookUp(mnemonic) => return Next::Push(Which::Reference(mnemonic)),
            Step::Insert(mnemonic) => {
                self.editor.insert_instruction(mnemonic);
                changed = true;
            }
        }
        self.catch_up_run();
        if self.then_memory && matches!(self.run, Some(Run::Over { .. })) {
            self.then_memory = false;
            return Next::Push(Which::Memory(memview::Config::program(::den::MEMORY)));
        }
        changed |= run != self.run;
        if changed {
            let selected = self.editor.selected();
            self.top = self.top.min(selected).max((selected + 1).saturating_sub(VISIBLE_ROWS));
            self.draw(framebuffer);
            // The whole screen was drawn afresh, so there are no dots to erase.
            self.dots = [None; 2];
        }
        if self.wheel.shown() {
            wheel_view::draw_sticks(framebuffer, &mut self.dots, [sticks.left, sticks.right]);
        }
        Next::Stay
    }

    /// A code in the catalogue: inserting closes it, and turning a page keeps it open.
    fn choose_in_catalogue(&mut self, code: u8) -> Outcome {
        let Some(page) = self.catalogue else { return Outcome::Unchanged };
        match catalogue::choose(page, code) {
            Some(Choice::Insert(mnemonic)) => {
                self.catalogue = None;
                self.editor.insert_instruction(mnemonic)
            }
            Some(turn) => {
                self.catalogue = Some(catalogue::turn(page, turn));
                Outcome::Changed
            }
            None => Outcome::Unchanged,
        }
    }

    /// The codes to draw. Letting go of RT closes the catalogue. Its codes reopen only with
    /// the controller's next report after a page is turned, so they're shown meanwhile.
    fn codes_shown(&mut self) -> Option<Open> {
        let right_held = input::pad().is_some_and(|pad| held(&pad, Trigger::Right));
        if !right_held {
            self.catalogue = None;
        }
        let waiting = self.catalogue.map(|_| Open { trigger: Trigger::Right, first: None });
        input::codes().or(waiting)
    }

    /// A page command goes on to the Playground and takes effect there, as at the Menu.
    pub fn command(&self) -> Next {
        Next::Push(Which::Playground)
    }

    /// Draws it all afresh, as an empty program's instructions aren't only the help line.
    pub fn change_device(&mut self, framebuffer: &Framebuffer) {
        self.draw(framebuffer);
        self.dots = [None; 2];
    }

    fn draw(&self, framebuffer: &Framebuffer) {
        framebuffer.fill(BLACK);
        if let Some(Open { trigger: Trigger::Right, first }) = self.codes {
            match self.catalogue {
                Some(page) => catalogue_view::draw(framebuffer, page, first),
                None => table_view::draw(framebuffer, first),
            }
            self.draw_help(framebuffer);
            return;
        }
        if self.wheel.shown() {
            wheel_view::draw(framebuffer, &self.wheel);
            self.draw_help(framebuffer);
            return;
        }
        self.draw_title(framebuffer);
        if self.codes.is_none() {
            put(framebuffer, LEFT + ADDRESS_COLUMN * CELL_WIDTH, HEADINGS_ROW, b"ADDR", DIM);
        }
        put(framebuffer, LEFT + TEXT_COLUMN * CELL_WIDTH, HEADINGS_ROW, b"INSTRUCTION", DIM);
        put(framebuffer, LEFT + HEX_COLUMN * CELL_WIDTH, HEADINGS_ROW, b"HEX", DIM);
        framebuffer.fill_rect(DIVIDER_X, 0, DIVIDER_WIDTH, row_top(HELP_ROW), FIXED_BITS);
        self.draw_program(framebuffer);
        let rows = self.editor.words().len();
        match self.editor.mode() {
            // The list would be under the codes, which leave it anyway.
            Mode::Picking { .. } if self.codes.is_some() => {}
            Mode::Picking { chosen } => list_view::draw(framebuffer, &self.editor, chosen),
            Mode::Program if self.run.is_some() && self.codes.is_none() => self.run.into_iter().for_each(|run| run::draw(framebuffer, run)),
            Mode::Program => instruction_view::draw(framebuffer, &self.editor, None),
            Mode::Instruction { operand } => instruction_view::draw(framebuffer, &self.editor, Some(operand)),
            Mode::Form => instruction_view::draw(framebuffer, &self.editor, None),
            Mode::Digits(entry) => {
                instruction_view::draw(framebuffer, &self.editor, Some(entry.operand));
                digits_chart::draw(framebuffer, PANEL_LEFT, row_top(DIGITS_ROW), &entry.number);
            }
            Mode::Jumping(number) => {
                places_view::draw_address(framebuffer, &number, rows);
                digits_chart::draw(framebuffer, PANEL_LEFT, row_top(DIGITS_ROW), &number);
            }
        }
        if let Some(open) = self.codes {
            places_view::draw_codes(framebuffer, open, rows);
        }
        self.draw_help(framebuffer);
    }

    fn draw_program(&self, framebuffer: &Framebuffer) {
        let words = self.editor.words();
        if words.is_empty() {
            for (line, text) in help::EMPTY.iter().enumerate() {
                super::hint::draw(framebuffer, LEFT, row_top(FIRST_PROGRAM_ROW + line), text.get(input::device()), DIM);
            }
            return;
        }
        let choosing = self.codes.filter(|open| open.trigger == Trigger::Left);
        for (line, index) in (self.top..words.len()).take(VISIBLE_ROWS).enumerate() {
            let row = FIRST_PROGRAM_ROW + line;
            let selected = index == self.editor.selected();
            let editing = selected && matches!(self.editor.mode(), Mode::Instruction { .. } | Mode::Form | Mode::Digits(_));
            if editing {
                let top = row_top(row);
                framebuffer.fill_rect(0, top, DIVIDER_X, ROW_HEIGHT, ACCENT);
                framebuffer.fill_rect(EDITING_OUTLINE, top + EDITING_OUTLINE, DIVIDER_X - 2 * EDITING_OUTLINE, ROW_HEIGHT - 2 * EDITING_OUTLINE, EDITING_BACKGROUND);
            } else if selected {
                framebuffer.fill_rect(0, row_top(row), DIVIDER_X, ROW_HEIGHT, SELECTED_BACKGROUND);
            }
            let faded = choosing.and_then(|open| open.first).is_some_and(|first| first != rows::first(line));
            let shade = |color| if faded { FADED } else { color };
            let color = shade(if selected && !editing { ACCENT } else { TEXT_COLOR });
            let address_left = LEFT + ADDRESS_COLUMN * CELL_WIDTH;
            if choosing.is_some() {
                let top = row_top(row) + (ROW_HEIGHT - button_pictures::PIXELS) / 2;
                for (step, button) in rows::buttons(line).into_iter().enumerate() {
                    button_pictures::draw(framebuffer, address_left + step * CODE_STEP, top, button, if faded { Shade::Faded } else { Shade::Full });
                }
            } else {
                if selected {
                    put(framebuffer, LEFT, row, if editing { b"*" } else { b">" }, color);
                }
                let mut address = Text::<8>::new();
                let _ = write!(address, "{:04x}", index * INSTRUCTION_BYTES);
                put(framebuffer, address_left, row, address.as_bytes(), DIM);
            }
            let mut text = Text::<64>::new();
            let _ = write_word(words[index], &mut text);
            put(framebuffer, LEFT + TEXT_COLUMN * CELL_WIDTH, row, text.as_bytes(), color);
            if let Some(target) = branch::target(words[index], index) {
                let mut landing = Text::<16>::new();
                let _ = landing.write_str("-> ").and_then(|()| branch::write_address(target, &mut landing));
                let inside = (0..(words.len() * INSTRUCTION_BYTES) as i64).contains(&target);
                let left = LEFT + (TEXT_COLUMN + text.as_bytes().len() + 1) * CELL_WIDTH;
                put(framebuffer, left, row, landing.as_bytes(), shade(if inside { DIM } else { BAD }));
            }
            let mut hex = Text::<8>::new();
            let _ = write!(hex, "{:08x}", words[index]);
            put(framebuffer, LEFT + HEX_COLUMN * CELL_WIDTH, row, hex.as_bytes(), shade(DIM));
        }
    }

    fn draw_help(&self, framebuffer: &Framebuffer) {
        framebuffer.fill_rect(0, row_top(HELP_ROW), framebuffer.width, ROW_HEIGHT, HELP_BACKGROUND);
        let help = match self.codes {
            Some(open) if self.catalogue.is_some() => help::catalogue(open),
            Some(open) => help::codes(open),
            None if self.wheel.shown() => help::WHEEL,
            None if self.level.is_some() && self.run.is_none() && self.editor.mode() == Mode::Program => help::LEVEL.get(input::device()),
            None => self.run.map_or_else(|| help::for_mode(self.editor.mode()), help::for_run).get(input::device()),
        };
        super::hint::draw(framebuffer, LEFT, row_top(HELP_ROW), help, TEXT_COLOR);
    }
}
