//! Where the editor's program came from, and so where saving it goes: a file, or an example,
//! which gets a file of its own, a copy, only once it's changed, so opening one to look at or
//! run it leaves nothing behind. This decides; the kernel's editor reads and writes the files.

use crate::examples::{copy_name, EXAMPLES};
use crate::programs::Name;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    /// Its file, once it has one.
    file: Option<Name>,
    /// The example it began as, by its place in `EXAMPLES`, until the list is shown again.
    example: Option<usize>,
}

impl Source {
    pub fn file(name: Name) -> Self {
        Self { file: Some(name), example: None }
    }

    pub fn example(index: usize) -> Self {
        Self { file: None, example: Some(index).filter(|&index| index < EXAMPLES.len()) }
    }

    /// Its file's name, if it has one yet.
    pub fn name(&self) -> Option<Name> {
        self.file
    }

    pub fn example_index(&self) -> Option<usize> {
        self.example
    }

    /// What the title calls it.
    pub fn shown(&self) -> &[u8] {
        match (&self.file, self.example) {
            (Some(name), _) => name.shown(),
            (None, Some(index)) => EXAMPLES[index].name.as_bytes(),
            (None, None) => b"",
        }
    }

    /// Whether it's an example no copy has been made of yet.
    pub fn is_example(&self) -> bool {
        self.file.is_none() && self.example.is_some()
    }

    /// The file to save `words` to, if they need saving: a file's, if they're `unsaved`, or
    /// for an example, a new copy's, named among `names`, if they differ from it.
    pub fn to_save(&self, words: &[u32], unsaved: bool, names: &[Name]) -> Option<Name> {
        match (self.file, self.example) {
            (Some(name), _) => unsaved.then_some(name),
            (None, Some(index)) if words != EXAMPLES[index].words => copy_name(&EXAMPLES[index], names),
            _ => None,
        }
    }

    /// It's been saved as `name`, from which on it's that file.
    pub fn saved_as(&mut self, name: Name) {
        self.file = Some(name);
    }

    /// Back at the list, it's no longer the example's: opening that again starts afresh.
    pub fn leave_example(&mut self) {
        self.example = None;
    }
}
