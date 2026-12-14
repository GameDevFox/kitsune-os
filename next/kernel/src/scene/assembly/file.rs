//! The editor's program on the card: loading it, saving it where `editor::source` says, and
//! keeping the editor's whole state between showings, so coming back from a scene on top
//! finds the same row and mode.

use core::cell::UnsafeCell;

use editor::examples::EXAMPLES;
use editor::programs::{List, Name};
use editor::source::Source;
use editor::{Editor, MAX_FILE_BYTES};

use super::Assembly;
use crate::taiga;

/// The editor, where its program came from, and its first row on the screen, kept while it
/// isn't showing.
struct Kept(UnsafeCell<Option<(Source, Editor, usize)>>);

// SAFETY: only the main loop uses this, on one core, and interrupt handlers never do.
unsafe impl Sync for Kept {}

static KEPT: Kept = Kept(UnsafeCell::new(None));

fn kept() -> &'static mut Option<(Source, Editor, usize)> {
    // SAFETY: see `Kept`, and no caller keeps this across another call to it.
    unsafe { &mut *KEPT.0.get() }
}

fn load(name: Name) -> Editor {
    let mut file = [0; MAX_FILE_BYTES];
    match taiga::read(name.file(), &mut file) {
        Some(length) => Editor::load(&file[..length]).unwrap_or_else(|| {
            println!("Editor: the saved program isn't one this understands, so starting afresh.");
            Editor::new()
        }),
        None => Editor::new(),
    }
}

/// The editor for `source`: what was kept, if it was this, or else afresh, with its first row
/// on the screen.
pub(super) fn open(source: Source) -> (Source, Editor, usize) {
    let same = |kept: &Source| match (source.name(), source.example_index()) {
        (Some(name), _) => kept.name() == Some(name),
        (None, Some(index)) => kept.example_index() == Some(index),
        (None, None) => false,
    };
    match kept().take() {
        Some((kept_source, editor, top)) if same(&kept_source) => (kept_source, editor, top),
        // What was kept was saved when it was hidden.
        _ => {
            let editor = match (source.name(), source.example_index()) {
                (Some(name), _) => load(name),
                (None, Some(index)) => Editor::with_program(EXAMPLES[index].words),
                (None, None) => Editor::new(),
            };
            (source, editor, 0)
        }
    }
}

/// Keeps the editor for next time.
pub(super) fn keep(source: Source, editor: Editor, top: usize) {
    *kept() = Some((source, editor, top));
}

/// The program the editor last had open, which the Programs list selects on coming back.
pub fn last_opened() -> Option<Name> {
    kept().as_ref().and_then(|(source, _, _)| source.name())
}

/// Drops what's kept of `name`, as its file has been deleted, so a new program given the
/// same name later starts empty.
pub fn forget(name: Name) {
    if last_opened() == Some(name) {
        *kept() = None;
    }
}

/// Back at the list, an example opened from it again starts afresh, and one that was never
/// changed is gone.
pub fn back_at_list() {
    let Some((source, _, _)) = kept().as_mut() else { return };
    source.leave_example();
    if source.name().is_none() {
        *kept() = None;
    }
}

impl Assembly {
    /// Saves the program where it goes, if it needs saving: an example only once it's changed,
    /// as a copy.
    pub(super) fn save(&mut self) {
        let mut names = List::new();
        if self.source.is_example() {
            taiga::names(|file| names.add_file(file));
        }
        let Some(name) = self.source.to_save(self.editor.words(), self.editor.unsaved(), names.names()) else { return };
        let mut file = [0; MAX_FILE_BYTES];
        let length = self.editor.save(&mut file);
        match taiga::save(name.file(), &file[..length]) {
            Ok(()) => {
                self.editor.saved();
                self.source.saved_as(name);
                println!("Editor: saved {} instruction(s) to TaigaFS.", self.editor.words().len());
            }
            Err(error) => println!("Editor: couldn't save the program: {error:?}"),
        }
    }
}
