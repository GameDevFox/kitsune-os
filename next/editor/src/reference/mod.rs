//! What each instruction does, in plain words, for the editor's lookup: a line for the list,
//! and a page for when one is opened. Arm's data has the bits and the syntax but no
//! descriptions, so these are ours. An entry covers every form of one instruction, such as
//! `add`'s 64-bit and 32-bit ones, and a test holds that each form is in exactly one.
//!
//! A page is what all its forms share, then a line for each form: "A page is what all its
//! forms share, then each form" in `docs/vision.md`. Its paragraphs are separated by a blank
//! line, and laid out to the screen's width when drawn, so they're written as prose rather
//! than wrapped by hand; `page` lays them out, into as many pages as they take.
//!
//! They're in a file for each category of the catalogue.

mod arithmetic;
mod branch;
mod compare;
mod exclusive;
mod logic;
mod memory;
mod moving;
pub mod page;
mod shifts;
mod system;

/// The most a short description may be, to fit beside the list's instruction text.
pub const SHORT_MOST: usize = 40;

/// One form of an entry, with its line on the page.
pub struct FormText {
    /// Arm's name for it, in `aarch64::FORMS`.
    pub name: &'static str,
    /// What it is, in plain words, as "x, number": not Arm's name, which means nothing yet.
    pub label: &'static str,
    /// It written out, which a test assembles and checks is this form.
    pub example: &'static str,
    /// What's particular to it, if anything: what all the forms share is in `long`.
    pub note: &'static str,
}

/// A form's line, kept to one line of source per form.
pub const fn form(name: &'static str, label: &'static str, example: &'static str, note: &'static str) -> FormText {
    FormText { name, label, example, note }
}

pub struct Entry {
    /// How it's written, and how the lookup finds it.
    pub mnemonic: &'static str,
    /// Its forms; for an alias, the real forms it's inserted as. The first is the default, and
    /// the editor switches through them in this order.
    pub forms: &'static [FormText],
    /// Whether it's an alias, as `cmp` is of `subs`: "Aliases, both" in `docs/vision.md`.
    /// An alias's forms belong to the real instruction's entry, if it has one.
    pub alias: bool,
    pub short: &'static str,
    /// What all its forms share, above the list of them.
    pub long: &'static str,
}

impl Entry {
    /// Whether the form named `name` is one of this entry's.
    pub fn has_form(&self, name: &str) -> bool {
        self.forms.iter().any(|form| form.name == name)
    }
}

/// A group of entries by meaning, as the catalogue will show them.
pub struct Category {
    pub name: &'static str,
    pub entries: &'static [Entry],
}

/// The categories in the order of the buttons that will pick them, `actions::codes::BUTTONS`:
/// A, B, X, Y, then up, down, left and right on the D-pad, as agreed on 2026-12-11.
// A static, not a const: a const is copied into each function that reads it, and with it
// every entry's text: the kernel held four copies of the reference on 2026-12-11, six once
// switching forms read it too, and outgrew its file on the card.
pub static CATEGORIES: [Category; 8] = [
    Category { name: "arithmetic", entries: arithmetic::ENTRIES },
    Category { name: "branch", entries: branch::ENTRIES },
    Category { name: "move", entries: moving::ENTRIES },
    Category { name: "memory", entries: memory::ENTRIES },
    Category { name: "system", entries: system::ENTRIES },
    Category { name: "compare & select", entries: compare::ENTRIES },
    Category { name: "logic", entries: logic::ENTRIES },
    Category { name: "shifts & bits", entries: shifts::ENTRIES },
];

/// Every entry, by category.
pub fn entries() -> impl Iterator<Item = &'static Entry> {
    CATEGORIES.iter().flat_map(|category| category.entries)
}

/// The entry with this mnemonic.
pub fn find(mnemonic: &str) -> Option<&'static Entry> {
    entries().find(|entry| entry.mnemonic == mnemonic)
}

/// The entry a form, by its Arm name, belongs to, not counting aliases.
pub fn for_form(name: &str) -> Option<&'static Entry> {
    entries().find(|entry| !entry.alias && entry.has_form(name))
}
