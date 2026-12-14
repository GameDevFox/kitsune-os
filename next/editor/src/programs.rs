//! The Programs list, which sits between the Menu and the editor: "New program" first, then
//! each program, a TaigaFS file whose name ends in `.prg`, shown without it. Beside them are
//! the examples, in `examples.rs`, which Left and Right move between. Deleting asks
//! first, as X then A, so a double tap of X deletes nothing. This is what the list does with
//! each action, with nothing drawn and no files touched, so it's tested on the host; the
//! kernel's `scene/programs.rs` draws it and does what it asks. The word editor's documents
//! are listed the same way, as `Kind::Document`, without the examples.

use core::cmp::Ordering;

use crate::examples::{self, Spot, EXAMPLES};
use crate::names::natural;
pub use crate::names::{next_name, Kind, Name, DOCUMENT_ENDING, ENDING, LEVEL_PREFIX, NAME_BYTES};
use crate::{Action, PAGE_ROWS};

/// The most programs listed. TaigaFS holds more files, but a list this long is already
/// pages of scrolling.
pub const MAX_PROGRAMS: usize = 128;

/// What an action did to the list, for the scene showing it to carry out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListOutcome {
    Unchanged,
    /// Something to redraw.
    Changed,
    /// Make a new program and open it.
    New,
    Open(Name),
    /// Deleting was asked and confirmed: delete its file, then `remove` it.
    Delete(Name),
    /// Copy this example, by its place in `EXAMPLES`, and open the copy.
    Example(usize),
    /// Done with the list.
    Back,
}

/// The user's programs, or the examples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Programs,
    Examples,
}

/// The rows: "New program", then the programs in natural order; or the same for documents.
pub struct List {
    kind: Kind,
    names: [Name; MAX_PROGRAMS],
    count: usize,
    /// The row, where 0 is "New program" and each program is one past its index.
    selected: usize,
    /// Whether deleting the selected program has been asked, and waits for a confirm.
    asking: bool,
    column: Column,
    /// The example selected, while its column is.
    example: usize,
    /// The first of the user's rows on the screen, and how many fit.
    top: usize,
    visible: usize,
}

impl Default for List {
    fn default() -> Self {
        Self::new()
    }
}

impl List {
    pub fn new() -> Self {
        Self::of(Kind::Program)
    }

    pub fn of(kind: Kind) -> Self {
        let empty = Name::empty(kind);
        Self { kind, names: [empty; MAX_PROGRAMS], count: 0, selected: 0, asking: false, column: Column::Programs, example: 0, top: 0, visible: examples::MOST }
    }

    /// Adds the file `file` in its place, if it's one of the list's, not a level's program,
    /// and there's room.
    pub fn add_file(&mut self, file: &[u8]) {
        if let Some(name) = self.kind.name(file).filter(|_| !(self.kind == Kind::Program && file.starts_with(LEVEL_PREFIX))) {
            self.add(name);
        }
    }

    /// Adds `name` in its place, if there's room.
    pub fn add(&mut self, name: Name) {
        if self.full() {
            return;
        }
        let at = self.names().partition_point(|there| natural(there.shown(), name.shown()) == Ordering::Less);
        self.names.copy_within(at..self.count, at + 1);
        self.names[at] = name;
        self.count += 1;
    }

    /// Takes `name` out, keeping a row selected.
    pub fn remove(&mut self, name: Name) {
        let Some(at) = self.names().iter().position(|&there| there == name) else { return };
        self.names.copy_within(at + 1..self.count, at);
        self.count -= 1;
        self.selected = self.selected.min(self.count);
        self.asking = false;
    }

    pub fn names(&self) -> &[Name] {
        &self.names[..self.count]
    }

    pub fn full(&self) -> bool {
        self.count == MAX_PROGRAMS
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Whether the examples are beside it, as they are for programs.
    pub fn examples(&self) -> bool {
        self.kind == Kind::Program
    }

    pub fn column(&self) -> Column {
        self.column
    }

    pub fn example(&self) -> usize {
        self.example
    }

    /// Fits the screen to `visible` of the user's rows, returning the first that shows, which
    /// keeps the selected one in sight.
    pub fn scroll(&mut self, visible: usize) -> usize {
        self.visible = visible.clamp(1, examples::MOST);
        self.top = self.top.min(self.selected).max((self.selected + 1).saturating_sub(self.visible));
        self.top
    }

    /// The left trigger's codes for what's showing.
    pub fn codes(&self) -> examples::Codes {
        examples::codes((self.count + 1 - self.top).min(self.visible), self.examples())
    }

    /// Selects `name`'s row, if it's listed, as when coming back from editing it.
    pub fn select(&mut self, name: Name) {
        if let Some(at) = self.names().iter().position(|&there| there == name) {
            self.selected = at + 1;
            self.column = Column::Programs;
        }
    }

    /// The program deleting has been asked for, waiting for a confirm.
    pub fn asking(&self) -> Option<Name> {
        self.selected_name().filter(|_| self.asking)
    }

    fn selected_name(&self) -> Option<Name> {
        self.names().get(self.selected.checked_sub(1)?).copied()
    }

    fn select_row(&mut self, row: usize) -> ListOutcome {
        let row = row.min(self.count);
        if row == self.selected {
            return ListOutcome::Unchanged;
        }
        self.selected = row;
        ListOutcome::Changed
    }

    pub fn act(&mut self, action: Action) -> ListOutcome {
        if self.asking {
            // Only a confirm deletes; anything else, a second Delete too, keeps it.
            self.asking = false;
            return match (action, self.selected_name()) {
                (Action::Confirm, Some(name)) => ListOutcome::Delete(name),
                _ => ListOutcome::Changed,
            };
        }
        if let Action::Trigger(code) = action {
            return self.open(code);
        }
        if self.column == Column::Examples {
            return self.examples_act(action);
        }
        match action {
            Action::Right if self.examples() => {
                self.column = Column::Examples;
                ListOutcome::Changed
            }
            Action::Up => self.select_row(self.selected.saturating_sub(1)),
            Action::Down => self.select_row(self.selected + 1),
            Action::PageUp => self.select_row(self.selected.saturating_sub(PAGE_ROWS)),
            Action::PageDown => self.select_row(self.selected + PAGE_ROWS),
            Action::Home => self.select_row(0),
            Action::End => self.select_row(self.count),
            Action::Confirm => match self.selected_name() {
                Some(name) => ListOutcome::Open(name),
                None if self.full() => ListOutcome::Unchanged,
                None => ListOutcome::New,
            },
            Action::Delete if self.selected_name().is_some() => {
                self.asking = true;
                ListOutcome::Changed
            }
            Action::Back => ListOutcome::Back,
            _ => ListOutcome::Unchanged,
        }
    }

    fn examples_act(&mut self, action: Action) -> ListOutcome {
        let last = EXAMPLES.len() - 1;
        let example = match action {
            Action::Left => {
                self.column = Column::Programs;
                return ListOutcome::Changed;
            }
            Action::Confirm => return ListOutcome::Example(self.example),
            Action::Back => return ListOutcome::Back,
            Action::Up => self.example.saturating_sub(1),
            Action::Down => (self.example + 1).min(last),
            Action::PageUp => self.example.saturating_sub(PAGE_ROWS),
            Action::PageDown => (self.example + PAGE_ROWS).min(last),
            Action::Home => 0,
            Action::End => last,
            _ => return ListOutcome::Unchanged,
        };
        if example == self.example {
            return ListOutcome::Unchanged;
        }
        self.example = example;
        ListOutcome::Changed
    }

    /// Opens what a left trigger code picks, as the Menu's codes do, selecting it first.
    fn open(&mut self, code: u8) -> ListOutcome {
        match examples::at(code) {
            Some(Spot::Line(line)) if line < self.visible && self.top + line <= self.count => {
                self.column = Column::Programs;
                self.selected = self.top + line;
                self.act(Action::Confirm)
            }
            Some(Spot::Example(example)) if self.examples() => {
                self.column = Column::Examples;
                self.example = example;
                ListOutcome::Example(example)
            }
            _ => ListOutcome::Unchanged,
        }
    }
}
