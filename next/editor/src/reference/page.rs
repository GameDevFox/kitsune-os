//! Laying out an entry's page: its summary's paragraphs, then "Forms" and a line for each
//! form, its label, its example and its note, the note wrapping under itself. A page that
//! runs over is split into pages, turned whole, the user's preference over scrolling: a page
//! breaks between paragraphs or before a form, never inside one, unless one paragraph alone
//! is longer than a page. Forms have a blank line between them where there's room: unless
//! that would take another page, the user's choice on 2026-12-12.

use text_layout::wrap::wrap;

use super::{Entry, FormText};

/// The width of a line, in characters: a readable measure, well inside the screen.
pub const COLUMNS: usize = 100;
/// The lines a page has, below the instruction's name and short description.
pub const ROWS: usize = 26;
/// A form's line: indented, then its label, its example and its note, in columns.
pub const INDENT: usize = 2;
pub const LABEL_COLUMNS: usize = 16;
pub const EXAMPLE_COLUMNS: usize = 30;
pub const NOTE_LEFT: usize = INDENT + LABEL_COLUMNS + EXAMPLE_COLUMNS;
const NOTE_COLUMNS: usize = COLUMNS - NOTE_LEFT;
pub const FORMS_HEADING: &str = "Forms";

/// One line of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// A line of the summary.
    Text(&'static [u8]),
    Heading,
    /// A form's line, with the first line of its note.
    Form { label: &'static str, example: &'static str, note: &'static [u8] },
    /// More of a form's note, under its first line.
    Note(&'static [u8]),
}

/// A row placed: which page, and which line of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub page: usize,
    pub line: usize,
    pub row: Row,
}

#[derive(Clone, Copy)]
enum Block {
    Paragraph(&'static str),
    Heading,
    Form(&'static FormText),
}

fn blocks(entry: &'static Entry) -> impl Iterator<Item = Block> {
    let paragraphs = entry.long.split("\n\n").filter(|paragraph| !paragraph.is_empty()).map(Block::Paragraph);
    paragraphs.chain(core::iter::once(Block::Heading)).chain(entry.forms.iter().map(Block::Form))
}

fn rows(block: Block) -> impl Iterator<Item = Row> {
    let (text, columns) = match block {
        Block::Paragraph(text) => (text.as_bytes(), COLUMNS),
        Block::Heading => (&b""[..], COLUMNS),
        Block::Form(form) => (form.note.as_bytes(), NOTE_COLUMNS),
    };
    wrap(text, columns).enumerate().map(move |(index, line)| match block {
        Block::Paragraph(_) => Row::Text(line),
        Block::Heading => Row::Heading,
        Block::Form(form) if index == 0 => Row::Form { label: form.label, example: form.example, note: line },
        Block::Form(_) => Row::Note(line),
    })
}

/// Whether a blank line goes above it, after something else: between paragraphs, above the
/// forms, and between one form and the next if they're `spaced`. The first form follows the
/// heading straight away.
fn gap_above(block: Block, previous: Option<Block>, spaced: bool) -> usize {
    match (block, previous) {
        (Block::Form(_), Some(Block::Heading)) => 0,
        (Block::Form(_), _) => usize::from(spaced),
        (Block::Paragraph(_) | Block::Heading, _) => 1,
    }
}

/// Every row of `entry`'s page, placed on the pages it takes, with its forms spaced out if
/// that takes no more pages.
pub fn layout(entry: &'static Entry) -> impl Iterator<Item = Placed> {
    let spaced = last_page(placed(entry, true)) == last_page(placed(entry, false));
    placed(entry, spaced)
}

fn last_page(rows: impl Iterator<Item = Placed>) -> usize {
    rows.last().map_or(0, |placed| placed.page)
}

fn placed(entry: &'static Entry, spaced: bool) -> impl Iterator<Item = Placed> {
    let first_form = entry.forms.first();
    let mut previous = None;
    // Where the next block goes, counting every page's lines one after another.
    let mut at = 0;
    blocks(entry).flat_map(move |block| {
        let height = rows(block).count();
        // The heading keeps its first form with it, rather than ending a page alone.
        let kept = match block {
            Block::Heading => height + first_form.map_or(0, |form| rows(Block::Form(form)).count()),
            _ => height,
        };
        let line = at % ROWS;
        let gap = if line == 0 { 0 } else { gap_above(block, previous, spaced) };
        previous = Some(block);
        let start = if line > 0 && line + gap + kept > ROWS { at + ROWS - line } else { at + gap };
        at = start + height;
        rows(block).enumerate().map(move |(index, row)| Placed { page: (start + index) / ROWS, line: (start + index) % ROWS, row })
    })
}

/// How many pages `entry`'s takes.
pub fn pages(entry: &'static Entry) -> usize {
    layout(entry).last().map_or(1, |placed| placed.page + 1)
}
