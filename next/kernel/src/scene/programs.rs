//! The Programs list, between the Menu and the editor: "New program" first, then each
//! program on the card, the TaigaFS files ending in `.prg`. Confirm opens one, or makes a
//! new one named `program-` and a number; Delete asks, and only a confirm after it deletes;
//! Back returns to the Menu. The examples are in a column on the right: Right goes there, and
//! opening one opens it in the editor,
//! which saves a copy once it's changed. Holding the left trigger shows a code on everything, which
//! opens it. `editor::programs` decides what each action does; this draws
//! it and does what it asks to the files.
//!
//! Before there was a list, the one program was the file `program`, which the list renames
//! `program.prg` the first time it's shown.
//!
//! The word editor's documents are listed here too, the `.txt` files, the same way but for
//! the examples, which they haven't got.

use actions::codes::{Offers, Open};
use actions::device::ByDevice;
use actions::system::Trigger;
use editor::examples::{self, Spot, EXAMPLES};
use editor::programs::{next_name, Column, Kind, List, ListOutcome, Name, NAME_BYTES};
use editor::{Editor, MAX_FILE_BYTES};

use super::button_pictures::{self, Shade};
use super::{assembly, Next, Which};
use crate::input::{self, Action};
use crate::taiga;
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};
use super::about::same;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"Your programs. Open one to change it, or start a new one.");
const DOCUMENTS_ABOUT: ByDevice<&[u8]> = same(b"Your documents, for the word editor. Open one, or start a new one.");

// A name the list keeps must fit TaigaFS's.
const _: () = assert!(NAME_BYTES == taigafs::NAME_BYTES);

/// The one program from before the list, and what it becomes.
const OLD_PROGRAM: &[u8] = b"program";
const OLD_PROGRAM_NOW: &[u8] = b"program.prg";

/// The console's font, 16x30, as a grid of character cells, as the editor lays it out.
const CELL_WIDTH: usize = 16;
const ROW_HEIGHT: usize = 30;
const LEFT: usize = 16;
const TITLE_ROW: usize = 0;
const FIRST_ROW: usize = 2;
const HELP_ROW: usize = 35;
/// How many rows show at once, between the title and the help line.
const VISIBLE_ROWS: usize = HELP_ROW - FIRST_ROW - 1;
/// Where a row's text starts, after the space for its code, so holding the trigger moves
/// nothing.
const NAME_COLUMN: usize = 5;
/// The pointer, just before the name, as `> name`.
const POINTER_COLUMN: usize = NAME_COLUMN - 2;
const LIST_WIDTH: usize = 960;
const DIVIDER_WIDTH: usize = 2;
/// The examples' column, in cells, just past the divider, as the editor's right panel is.
const EXAMPLES_COLUMN: usize = 61;
/// Where an example's line goes, after the longest name.
const ABOUT_COLUMN: usize = 11;
/// From one button of a code to the next, the code showing in place of the pointer.
const CODE_STEP: usize = button_pictures::PIXELS + 4;

const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF80_8080;
const ACCENT: Color = 0xFFFB_923C;
const BAD: Color = 0xFFF0_4040;
const SELECTED_BACKGROUND: Color = 0xFF3A_2410;
const HELP_BACKGROUND: Color = 0xFF20_2020;
const DIVIDER: Color = 0xFF40_4040;
/// What a code's first button has ruled out.
const FADED: Color = 0xFF40_4040;

/// What's said for each kind of list.
struct Words {
    title: &'static [u8],
    new: &'static [u8],
    new_full: &'static [u8],
    help: ByDevice<&'static [u8]>,
    about: ByDevice<&'static [u8]>,
}

const PROGRAM_WORDS: Words = Words {
    title: b"Programs",
    new: b"New program",
    new_full: b"New program (the list is full)",
    help: ByDevice {
        controller: b"{Up}{Down} move   {Right} examples   {A} opens   hold {LT} to pick one   {X} deletes   {B} back",
        keyboard: b"Up/Down move   Right: examples   Enter opens   Del deletes   Backspace back",
    },
    about: ABOUT,
};
const DOCUMENT_WORDS: Words = Words {
    title: b"Documents",
    new: b"New document",
    new_full: b"New document (the list is full)",
    help: ByDevice {
        controller: b"{Up}{Down} move   {A} opens   hold {LT} to pick one   {X} deletes   {B} back",
        keyboard: b"Up/Down move   Enter opens   Del deletes   Backspace back",
    },
    about: DOCUMENTS_ABOUT,
};

fn words(kind: Kind) -> &'static Words {
    match kind {
        Kind::Program => &PROGRAM_WORDS,
        Kind::Document => &DOCUMENT_WORDS,
    }
}
const EXAMPLES_HELP: ByDevice<&[u8]> = ByDevice {
    controller: b"{Up}{Down} move   {Left} yours   {A} opens it   hold {LT} to pick one   {B} back",
    keyboard: b"Up/Down move   Left: yours   Enter opens it   Backspace back",
};
const CODES_HELP: &[u8] = b"press two buttons to open it   let go of {LT} to cancel";
const CODES_SECOND_HELP: &[u8] = b"now the second button   let go of {LT} to cancel";
const ASK_BEFORE: &[u8] = b"Delete ";
const ASK_AFTER: ByDevice<&[u8]> = ByDevice { controller: b"?  {A} deletes it; anything else keeps it", keyboard: b"?  Enter deletes it; anything else keeps it" };

pub struct Programs {
    list: List,
    /// The left trigger's codes as drawn.
    codes: Option<Open>,
}

fn put(framebuffer: &Framebuffer, column: usize, row: usize, text: &[u8], color: Color) {
    text::draw_scaled(framebuffer, LEFT + column * CELL_WIDTH, row * ROW_HEIGHT, 1, text, color);
}

/// Renames the program from before the list to `program.prg`, once.
fn rename_old_program() {
    let mut file = [0; MAX_FILE_BYTES];
    let Some(length) = taiga::read(OLD_PROGRAM, &mut file) else { return };
    if taiga::find(OLD_PROGRAM_NOW).is_some() {
        return;
    }
    match taiga::save(OLD_PROGRAM_NOW, &file[..length]).and_then(|()| taiga::delete(OLD_PROGRAM)) {
        Ok(()) => println!("Programs: renamed the old `program` to `program.prg`."),
        Err(error) => println!("Programs: couldn't rename the old `program`: {error:?}"),
    }
}

/// The scene that opens `name`: the assembly editor on a program, the word editor on a
/// document.
fn opening(name: Name) -> Which {
    match name.kind() {
        Kind::Program => Which::Editor(name),
        Kind::Document => Which::Document(name),
    }
}

impl Programs {
    pub fn show(framebuffer: &Framebuffer, kind: Kind) -> Self {
        let mut list = List::of(kind);
        if kind == Kind::Program {
            rename_old_program();
        }
        taiga::names(|file| list.add_file(file));
        let opened = match kind {
            Kind::Program => assembly::last_opened(),
            Kind::Document => super::word_editor::last_opened(),
        };
        if let Some(name) = opened {
            list.select(name);
        }
        if kind == Kind::Program {
            assembly::back_at_list();
        }
        let mut programs = Self { list, codes: None };
        programs.draw(framebuffer);
        programs
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) -> Next {
        let mut changed = false;
        for &action in actions {
            match self.list.act(action) {
                ListOutcome::Unchanged => {}
                ListOutcome::Changed => changed = true,
                ListOutcome::Back => return Next::Pop,
                ListOutcome::Open(name) => return Next::Push(opening(name)),
                ListOutcome::New => {
                    if let Some(name) = self.make_new() {
                        return Next::Push(opening(name));
                    }
                }
                ListOutcome::Delete(name) => {
                    self.delete(name);
                    changed = true;
                }
                ListOutcome::Example(index) => return Next::Push(Which::Example(index)),
            }
        }
        if changed || input::codes() != self.codes {
            self.draw(framebuffer);
        }
        Next::Stay
    }

    /// What the system button's panel says about it.
    pub fn about(&self) -> ByDevice<&'static [u8]> {
        words(self.list.kind()).about
    }

    /// Saves an empty program or document under the next name, so it's listed even if left
    /// empty.
    fn make_new(&mut self) -> Option<Name> {
        let name = next_name(self.list.kind(), self.list.names());
        let mut file = [0; MAX_FILE_BYTES];
        // An empty document is an empty file.
        let length = if self.list.kind() == Kind::Program { Editor::new().save(&mut file) } else { 0 };
        match taiga::save(name.file(), &file[..length]) {
            Ok(()) => {
                self.list.add(name);
                self.list.select(name);
                Some(name)
            }
            Err(error) => {
                println!("Programs: couldn't make a new one: {error:?}");
                None
            }
        }
    }

    fn delete(&mut self, name: Name) {
        match taiga::delete(name.file()) {
            Ok(()) => {
                self.list.remove(name);
                assembly::forget(name);
            }
            Err(error) => println!("Programs: couldn't delete one: {error:?}"),
        }
    }

    /// A page command goes on to the Playground and takes effect there, as at the Menu.
    pub fn command(&self) -> Next {
        Next::Push(Which::Playground)
    }

    /// The left trigger opens anything showing.
    pub fn offers(&self) -> Offers {
        Offers { left: self.list.codes(), ..Offers::NONE }
    }

    pub fn draw(&mut self, framebuffer: &Framebuffer) {
        let top = self.list.scroll(VISIBLE_ROWS);
        let codes = input::codes().filter(|open| open.trigger == Trigger::Left);
        self.codes = codes;
        let focus = self.list.column();
        let words = words(self.list.kind());
        framebuffer.fill(BLACK);
        put(framebuffer, 0, TITLE_ROW, words.title, ACCENT);
        if self.list.examples() {
            put(framebuffer, EXAMPLES_COLUMN, TITLE_ROW, b"Examples", ACCENT);
            framebuffer.fill_rect(LIST_WIDTH, 0, DIVIDER_WIDTH, HELP_ROW * ROW_HEIGHT, DIVIDER);
        }
        // The pointer, a code instead while the trigger's held, both before the name.
        let row = |spot: Spot, column: usize, line: usize, selected: bool, width: usize| -> (usize, Option<Shade>) {
            let screen_row = FIRST_ROW + line;
            if selected && codes.is_none() {
                let left = if column == 0 { 0 } else { LIST_WIDTH + DIVIDER_WIDTH };
                framebuffer.fill_rect(left, screen_row * ROW_HEIGHT, width, ROW_HEIGHT, SELECTED_BACKGROUND);
                put(framebuffer, column + POINTER_COLUMN, screen_row, b">", ACCENT);
            }
            let Some(open) = codes else { return (column + NAME_COLUMN, None) };
            let shade = if open.first.is_some_and(|first| first != examples::first(spot)) { Shade::Faded } else { Shade::Full };
            let picture_top = screen_row * ROW_HEIGHT + (ROW_HEIGHT - button_pictures::PIXELS) / 2;
            for (step, button) in examples::buttons(spot).into_iter().enumerate() {
                button_pictures::draw(framebuffer, LEFT + column * CELL_WIDTH + step * CODE_STEP, picture_top, button, shade);
            }
            (column + NAME_COLUMN, Some(shade))
        };
        let color = |shade: Option<Shade>, color| if shade == Some(Shade::Faded) { FADED } else { color };
        let rows = self.list.names().len() + 1;
        for (line, index) in (top..rows).take(VISIBLE_ROWS).enumerate() {
            let selected = focus == Column::Programs && index == self.list.selected();
            let (column, shade) = row(Spot::Line(line), 0, line, selected, LIST_WIDTH);
            let screen_row = FIRST_ROW + line;
            match index.checked_sub(1).map(|index| self.list.names()[index]) {
                Some(name) => put(framebuffer, column, screen_row, name.shown(), color(shade, TEXT_COLOR)),
                None if self.list.full() => put(framebuffer, column, screen_row, words.new_full, color(shade, DIM)),
                None => put(framebuffer, column, screen_row, words.new, color(shade, ACCENT)),
            }
        }
        for (index, example) in EXAMPLES.iter().enumerate().filter(|_| self.list.examples()) {
            let selected = focus == Column::Examples && index == self.list.example();
            let (column, shade) = row(Spot::Example(index), EXAMPLES_COLUMN, index, selected, framebuffer.width - LIST_WIDTH - DIVIDER_WIDTH);
            put(framebuffer, column, FIRST_ROW + index, example.name.as_bytes(), color(shade, TEXT_COLOR));
            put(framebuffer, column + ABOUT_COLUMN, FIRST_ROW + index, example.about.as_bytes(), color(shade, DIM));
        }
        framebuffer.fill_rect(0, HELP_ROW * ROW_HEIGHT, framebuffer.width, ROW_HEIGHT, HELP_BACKGROUND);
        let help = match (codes, focus) {
            (Some(Open { first: None, .. }), _) => CODES_HELP,
            (Some(_), _) => CODES_SECOND_HELP,
            (None, Column::Programs) => words.help.get(input::device()),
            (None, Column::Examples) => EXAMPLES_HELP.get(input::device()),
        };
        match self.list.asking() {
            Some(name) => {
                let shown = name.shown();
                put(framebuffer, 0, HELP_ROW, ASK_BEFORE, BAD);
                put(framebuffer, ASK_BEFORE.len(), HELP_ROW, shown, BAD);
                super::hint::draw(framebuffer, LEFT + (ASK_BEFORE.len() + shown.len()) * CELL_WIDTH, HELP_ROW * ROW_HEIGHT, ASK_AFTER.get(input::device()), BAD);
            }
            None => {
                super::hint::draw(framebuffer, LEFT, HELP_ROW * ROW_HEIGHT, help, DIM);
            }
        }
    }
}
