//! The assembly editor's logic, as "The assembly editor" in `docs/vision.md` describes: a
//! program of instruction words, which keys change, with nothing drawn here, so it's tested
//! on the host with made-up keys. The kernel's `scene/assembly.rs` draws it.
//!
//! It's a structure editor: instructions are picked from a list of the forms the `aarch64`
//! crate knows, and each operand is changed in place, so nothing is ever parsed but numbers.
#![cfg_attr(not(test), no_std)]

use aarch64::{alias, decode, encode, Form, ALIASES, FORMS, MAX_OPERANDS};
use actions::number::Number;
pub use actions::Action;

mod file;
mod forms;
pub mod branch;
pub mod catalogue;
pub mod digits;
pub mod examples;
mod names;
pub mod programs;
pub mod reference;
pub mod rows;
pub mod source;
pub mod table;
mod text;
mod starting;
mod values;
pub mod wheel;
pub use file::{MAX_FILE_BYTES, MAGIC};
pub use text::{write_word, Text};
use values::{parse, stepped};
pub use starting::{alias_word, starting_word};

/// The most instructions in a program: 4 KB of them, kept in a fixed array, as the kernel
/// has no allocator.
pub const MAX_ROWS: usize = 1024;
/// Rows Page Up and Page Down move by.
pub const PAGE_ROWS: usize = 16;
pub const FILTER_BYTES: usize = 16;
/// Room for a number being typed, such as `-0x8000000`.
pub const NUMBER_BYTES: usize = 24;
const INSTRUCTION_BYTES: i64 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Moving between rows.
    Program,
    /// On one operand of the selected row.
    Instruction { operand: usize },
    /// On the selected row's form, above its operands, if it has more than one.
    Form,
    /// Choosing an instruction to insert, from the forms whose mnemonic starts with the
    /// filter: the `chosen`th of them.
    Picking { chosen: usize },
    /// Entering an operand's number a hex digit at a time.
    Digits(digits::Entry),
    /// Entering an address to jump to, the same way.
    Jumping(Number),
}

/// What a key did, for whoever's showing the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Unchanged,
    /// Something to redraw.
    Changed,
    /// Asked to look up an instruction, by its mnemonic, for its reference page.
    LookUp(&'static str),
}

pub struct Editor {
    words: [u32; MAX_ROWS],
    rows: usize,
    selected: usize,
    mode: Mode,
    filter: Text<FILTER_BYTES>,
    /// The number being typed into the operand, empty when none is.
    number: Text<NUMBER_BYTES>,
    /// Whether that number fits the operand, and so is in the word.
    number_fits: bool,
    /// Whether the program has changed since it was saved or loaded.
    unsaved: bool,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

impl Editor {
    pub const fn new() -> Self {
        Self::with_words([0; MAX_ROWS], 0)
    }

    /// An unsaved program of `words`, as many as fit.
    pub fn with_program(words: &[u32]) -> Self {
        let rows = words.len().min(MAX_ROWS);
        let mut all = [0; MAX_ROWS];
        all[..rows].copy_from_slice(&words[..rows]);
        Self { unsaved: true, ..Self::with_words(all, rows) }
    }

    const fn with_words(words: [u32; MAX_ROWS], rows: usize) -> Self {
        Self { words, rows, selected: 0, mode: Mode::Program, filter: Text::new(), number: Text::new(), number_fits: true, unsaved: false }
    }

    pub fn words(&self) -> &[u32] {
        &self.words[..self.rows]
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn filter(&self) -> &[u8] {
        self.filter.as_bytes()
    }

    /// The number being typed into the operand, and whether it fits, if one is.
    pub fn number(&self) -> Option<(&[u8], bool)> {
        (!self.number.is_empty()).then(|| (self.number.as_bytes(), self.number_fits))
    }

    pub fn unsaved(&self) -> bool {
        self.unsaved
    }

    pub fn saved(&mut self) {
        self.unsaved = false;
    }

    /// The forms the filter picks, in `FORMS`' order.
    pub fn matches(&self) -> impl Iterator<Item = &'static Form> + '_ {
        // Only those chosen for writing, which are the table's: see "One list of forms" in
        // `docs/vision.md`. Every instruction has a page, as the catalogue offers them all.
        let chosen = |form: &Form| reference::for_form(form.name).is_some_and(|entry| table::holds(entry.mnemonic));
        FORMS.iter().filter(move |form| chosen(form) && form.mnemonic.as_bytes().starts_with(self.filter.as_bytes()))
    }

    /// Which of its forms the selected row is, from 0, and how many it has, if more than one.
    pub fn forms(&self) -> Option<(usize, usize)> {
        forms::place(self.selected_form()?.0)
    }

    /// The selected row's form and its operands' values, if it has a row and is one.
    pub fn selected_form(&self) -> Option<(&'static Form, [i64; MAX_OPERANDS])> {
        decode(*self.words().get(self.selected)?)
    }

    /// Goes to row `index`, if there is one, from any mode, leaving what was being edited or
    /// picked as it is.
    pub fn go_to(&mut self, index: usize) -> Outcome {
        if index >= self.rows {
            return Outcome::Unchanged;
        }
        self.filter.clear();
        self.number.clear();
        self.selected = index;
        self.mode = Mode::Program;
        Outcome::Changed
    }

    /// Inserts the instruction `mnemonic` names, in its first form, the 64-bit one where
    /// there are two, below the selected row, as Enter in the list does, from any mode. An
    /// alias goes in as its real form with the alias's fixed operands, starting on the first
    /// operand it leaves free.
    pub fn insert_instruction(&mut self, mnemonic: &str) -> Outcome {
        let Some(entry) = reference::find(mnemonic) else { return Outcome::Unchanged };
        let Some(name) = entry.forms.first().map(|form| form.name) else { return Outcome::Unchanged };
        let Some(form) = FORMS.iter().find(|form| form.name == name) else { return Outcome::Unchanged };
        self.filter.clear();
        self.number.clear();
        if !entry.alias {
            return self.insert(form);
        }
        let Some(alias) = ALIASES.iter().find(|alias| alias.mnemonic == mnemonic && alias.form == name) else { return Outcome::Unchanged };
        let first = (0..form.operands.len()).find(|index| alias.fixed.iter().all(|(fixed, _)| fixed != index));
        self.insert_word(alias_word(form, alias), first)
    }

    /// Does what `action` does in the mode it's in. Leaving isn't the editor's: the scene
    /// around it leaves on `Action::Leave`.
    pub fn act(&mut self, action: Action) -> Outcome {
        match self.mode {
            Mode::Program => self.program_act(action),
            Mode::Instruction { operand } => self.instruction_act(action, operand),
            Mode::Form => self.form_act(action),
            Mode::Picking { chosen } => self.picking_act(action, chosen),
            Mode::Digits(entry) => self.digits_act(action, entry),
            Mode::Jumping(number) => self.jumping_act(action, number),
        }
    }

    /// The selected row's instruction, for its reference page, if it's one with a page.
    fn look_up_selected(&self) -> Outcome {
        let Some((form, values)) = self.selected_form() else { return Outcome::Unchanged };
        // A row read as an alias with a page of its own opens that, as `cmp` rather than `subs`.
        let as_alias = alias(form, &values[..form.operands.len()]).and_then(|alias| reference::find(alias.mnemonic)).filter(|entry| entry.alias);
        match as_alias.or_else(|| reference::for_form(form.name)) {
            Some(entry) => Outcome::LookUp(entry.mnemonic),
            None => Outcome::Unchanged,
        }
    }

    fn select(&mut self, row: usize) -> Outcome {
        let row = row.min(self.rows.saturating_sub(1));
        if row == self.selected {
            return Outcome::Unchanged;
        }
        self.selected = row;
        Outcome::Changed
    }

    fn program_act(&mut self, action: Action) -> Outcome {
        match action {
            Action::Up => self.select(self.selected.saturating_sub(1)),
            Action::Down => self.select(self.selected + 1),
            Action::PageUp => self.select(self.selected.saturating_sub(PAGE_ROWS)),
            Action::PageDown => self.select(self.selected + PAGE_ROWS),
            Action::Home => self.select(0),
            Action::End => self.select(self.rows),
            // Editing starts on the form, if there's a choice of them, the user's choice on
            // 2026-12-11, and otherwise on the first operand.
            Action::Confirm if self.forms().is_some() => {
                self.mode = Mode::Form;
                Outcome::Changed
            }
            Action::Confirm => match self.selected_form() {
                Some((form, _)) if !form.operands.is_empty() => {
                    self.mode = Mode::Instruction { operand: 0 };
                    Outcome::Changed
                }
                _ => Outcome::Unchanged,
            },
            Action::Delete => self.remove(),
            Action::LookUp => self.look_up_selected(),
            Action::Char(letter) if letter.is_ascii_alphabetic() => {
                self.filter.clear();
                self.filter.push(letter.to_ascii_lowercase());
                self.mode = Mode::Picking { chosen: 0 };
                Outcome::Changed
            }
            _ => Outcome::Unchanged,
        }
    }

    fn remove(&mut self) -> Outcome {
        if self.rows == 0 {
            return Outcome::Unchanged;
        }
        self.words.copy_within(self.selected + 1..self.rows, self.selected);
        self.rows -= 1;
        self.selected = self.selected.min(self.rows.saturating_sub(1));
        self.unsaved = true;
        Outcome::Changed
    }

    fn picking_act(&mut self, action: Action, chosen: usize) -> Outcome {
        let count = self.matches().count();
        match action {
            Action::Up => self.mode = Mode::Picking { chosen: chosen.saturating_sub(1) },
            Action::Down => self.mode = Mode::Picking { chosen: (chosen + 1).min(count.saturating_sub(1)) },
            // A step back: one letter of the filter, and out of the list with the last.
            Action::Back => {
                self.filter.pop();
                self.mode = if self.filter.is_empty() { Mode::Program } else { Mode::Picking { chosen: 0 } };
            }
            Action::LookUp => {
                let entry = self.matches().nth(chosen).and_then(|form| reference::for_form(form.name));
                return entry.map_or(Outcome::Unchanged, |entry| Outcome::LookUp(entry.mnemonic));
            }
            Action::Char(byte) if byte.is_ascii_alphanumeric() => {
                self.filter.push(byte.to_ascii_lowercase());
                self.mode = Mode::Picking { chosen: 0 };
            }
            Action::Confirm => {
                let Some(form) = self.matches().nth(chosen) else { return Outcome::Unchanged };
                return self.insert(form);
            }
            _ => return Outcome::Unchanged,
        }
        Outcome::Changed
    }

    /// Inserts `form` below the selected row, as `starting_word` has it, and moves to its
    /// form, if it has a choice of them, as editing does, or else its first operand, if any.
    fn insert(&mut self, form: &'static Form) -> Outcome {
        let outcome = self.insert_word(starting_word(form), (!form.operands.is_empty()).then_some(0));
        if self.mode != Mode::Program && self.forms().is_some() {
            self.mode = Mode::Form;
        }
        outcome
    }

    /// Inserts `word` below the selected row, then edits operand `first`, or goes back to the
    /// program if there's none.
    fn insert_word(&mut self, word: u32, first: Option<usize>) -> Outcome {
        if self.rows == MAX_ROWS {
            self.mode = Mode::Program;
            return Outcome::Changed;
        }
        let at = if self.rows == 0 { 0 } else { self.selected + 1 };
        self.words.copy_within(at..self.rows, at + 1);
        self.words[at] = word;
        self.rows += 1;
        self.selected = at;
        self.unsaved = true;
        self.mode = first.map_or(Mode::Program, |operand| Mode::Instruction { operand });
        Outcome::Changed
    }

    fn instruction_act(&mut self, action: Action, operand: usize) -> Outcome {
        let Some((form, values)) = self.selected_form() else {
            self.mode = Mode::Program;
            return Outcome::Changed;
        };
        let last = form.operands.len().saturating_sub(1);
        match action {
            // The operands are listed down the screen, so Up and Down move between them,
            // and Left and Right change one, the user's choice on 2026-12-08.
            // Above the first operand is the form, if there's a choice of them.
            Action::Up if operand == 0 && self.forms().is_some() => {
                self.number.clear();
                self.mode = Mode::Form;
            }
            Action::Up | Action::Down => {
                let operand = if action == Action::Up { operand.saturating_sub(1) } else { (operand + 1).min(last) };
                self.number.clear();
                self.mode = Mode::Instruction { operand };
            }
            Action::Confirm => {
                self.number.clear();
                self.mode = Mode::Program;
            }
            // A step back: one digit of the number being typed, or out of the instruction.
            Action::Back if !self.number.is_empty() => {
                self.number.pop();
                self.typed(form, values, operand);
            }
            Action::Back => self.mode = Mode::Program,
            Action::LookUp => return self.look_up_selected(),
            Action::EnterNumber => return self.enter_number(operand),
            Action::Left | Action::Right => {
                self.number.clear();
                let step = if action == Action::Right { 1 } else { -1 };
                self.set(form, values, operand, stepped(form.operands[operand], values[operand], step));
            }
            Action::Char(byte) if byte.is_ascii_hexdigit() || byte == b'x' || byte == b'-' => {
                self.number.push(byte.to_ascii_lowercase());
                self.typed(form, values, operand);
            }
            _ => return Outcome::Unchanged,
        }
        Outcome::Changed
    }

    fn form_act(&mut self, action: Action) -> Outcome {
        match action {
            Action::Down => self.mode = Mode::Instruction { operand: 0 },
            Action::Confirm | Action::Back => self.mode = Mode::Program,
            Action::LookUp => return self.look_up_selected(),
            Action::Left | Action::Right => {
                let step = if action == Action::Right { 1 } else { -1 };
                let Some(word) = self.selected_form().and_then(|(form, values)| forms::switched(form, &values, step)) else { return Outcome::Unchanged };
                self.words[self.selected] = word;
                self.unsaved = true;
            }
            _ => return Outcome::Unchanged,
        }
        Outcome::Changed
    }

    /// Puts the number typed so far in the operand, if it fits there.
    fn typed(&mut self, form: &'static Form, values: [i64; MAX_OPERANDS], operand: usize) {
        self.number_fits = parse(self.number.as_bytes()).is_some_and(|value| self.set(form, values, operand, value));
    }

    /// Puts `value` in the selected row's operand, returning whether it fits there.
    fn set(&mut self, form: &'static Form, mut values: [i64; MAX_OPERANDS], operand: usize, value: i64) -> bool {
        values[operand] = value;
        let Ok(word) = encode(form, &values[..form.operands.len()]) else { return false };
        if self.words[self.selected] != word {
            self.words[self.selected] = word;
            self.unsaved = true;
        }
        true
    }
}
