//! An instruction's page from the reference, `editor/src/reference/`, opened on top of the
//! editor by Y on the wheel: what its forms share, then a line for each, laid out by
//! `editor::reference::page`. A page that runs over is split into pages, turned whole with
//! the right stick's up and down or the D-pad's left and right, or Page Up, Page Down, Left
//! and Right. It's only for reading, so B closes it as well as Escape: the page saying it's
//! done, where View or Escape is the loop popping whatever's on top.

use actions::device::ByDevice;
use editor::reference::page::{self, Row, FORMS_HEADING, INDENT, NOTE_LEFT};
use editor::reference::{self, Entry};
use editor::Text;
use text_layout::code::spans;

use super::Next;
use crate::input::{self, Action};
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};
use super::about::same;
use core::fmt::Write;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"What an instruction does, and how to write it.");

const CELL_WIDTH: usize = 16;
const ROW_HEIGHT: usize = 30;
/// The mnemonic, drawn twice the size of the rest.
const HEADING_SCALE: usize = 2;
const LEFT: usize = 160;
const HEADING_TOP: usize = 90;
const SHORT_ROW: usize = 6;
/// The first of the page's `page::ROWS` lines.
const LONG_ROW: usize = 8;
const HELP_ROW: usize = 35;
/// Where "1/2" goes, right of the mnemonic, when there's more than one page.
const PAGE_MARK_LEFT: usize = LEFT + page::COLUMNS * CELL_WIDTH - PAGE_MARK_BYTES * CELL_WIDTH;
const PAGE_MARK_BYTES: usize = 8;

const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF80_8080;
const ACCENT: Color = 0xFFFB_923C;
/// Code in the text, between backticks, in the colour instructions have in the editor.
const CODE: Color = ACCENT;
const HELP_BACKGROUND: Color = 0xFF20_2020;

const HELP: ByDevice<&[u8]> = ByDevice { controller: b"{B} back   {View} leaves", keyboard: b"Backspace back   Esc leaves" };
const HELP_PAGES: ByDevice<&[u8]> = ByDevice { controller: b"{Left}{Right} or {RS} turns the page   {B} back   {View} leaves", keyboard: b"Left/Right or Page Up/Down turns the page   Backspace back   Esc leaves" };

pub struct ReferencePage {
    entry: Option<&'static Entry>,
    page: usize,
    pages: usize,
}

impl ReferencePage {
    pub fn show(framebuffer: &Framebuffer, mnemonic: &str) -> Self {
        let entry = reference::find(mnemonic);
        let page = Self { entry, page: 0, pages: entry.map_or(1, page::pages) };
        framebuffer.fill(BLACK);
        text::draw_scaled(framebuffer, LEFT, HEADING_TOP, HEADING_SCALE, mnemonic.as_bytes(), ACCENT);
        match entry {
            Some(entry) => put(framebuffer, LEFT, SHORT_ROW, entry.short.as_bytes(), DIM),
            None => put(framebuffer, LEFT, SHORT_ROW, b"No page for this one yet.", DIM),
        }
        page.draw_page(framebuffer);
        page.draw_help(framebuffer);
        page
    }

    /// Draws the page showing, and which of how many it is.
    fn draw_page(&self, framebuffer: &Framebuffer) {
        framebuffer.fill_rect(0, LONG_ROW * ROW_HEIGHT, framebuffer.width, page::ROWS * ROW_HEIGHT, BLACK);
        framebuffer.fill_rect(PAGE_MARK_LEFT, HEADING_TOP, PAGE_MARK_BYTES * CELL_WIDTH, ROW_HEIGHT, BLACK);
        let Some(entry) = self.entry else { return };
        if self.pages > 1 {
            let mut mark = Text::<PAGE_MARK_BYTES>::new();
            let _ = write!(mark, "{}/{}", self.page + 1, self.pages);
            text::draw_scaled(framebuffer, PAGE_MARK_LEFT, HEADING_TOP, 1, mark.as_bytes(), DIM);
        }
        let mut in_code = false;
        for placed in page::layout(entry).filter(|placed| placed.page == self.page) {
            let row = LONG_ROW + placed.line;
            match placed.row {
                Row::Text(line) => in_code = code_line(framebuffer, LEFT, row, line, in_code),
                Row::Heading => put(framebuffer, LEFT, row, FORMS_HEADING.as_bytes(), ACCENT),
                Row::Form { label, example, note } => {
                    let label_left = LEFT + INDENT * CELL_WIDTH;
                    put(framebuffer, label_left, row, label.as_bytes(), TEXT_COLOR);
                    put(framebuffer, label_left + page::LABEL_COLUMNS * CELL_WIDTH, row, example.as_bytes(), CODE);
                    in_code = code_line(framebuffer, LEFT + NOTE_LEFT * CELL_WIDTH, row, note, false);
                }
                Row::Note(line) => in_code = code_line(framebuffer, LEFT + NOTE_LEFT * CELL_WIDTH, row, line, in_code),
            }
        }
    }

    /// Draws the help line, for the device last used.
    pub fn draw_help(&self, framebuffer: &Framebuffer) {
        let help = if self.pages > 1 { HELP_PAGES } else { HELP };
        framebuffer.fill_rect(0, HELP_ROW * ROW_HEIGHT, framebuffer.width, ROW_HEIGHT, HELP_BACKGROUND);
        super::hint::draw(framebuffer, CELL_WIDTH, HELP_ROW * ROW_HEIGHT, help.get(input::device()), DIM);
    }

    /// Back closes it, the page saying it's done; Leave is the loop's, which pops it too.
    /// Left and right, and the right stick's up and down, turn the page.
    pub fn frame(&mut self, framebuffer: &Framebuffer, actions: &[Action]) -> Next {
        for &action in actions {
            let turned = match action {
                Action::Back => return Next::Pop,
                Action::Right | Action::PageDown => (self.page + 1 < self.pages).then(|| self.page + 1),
                Action::Left | Action::PageUp => self.page.checked_sub(1),
                _ => None,
            };
            if let Some(page) = turned {
                self.page = page;
                self.draw_page(framebuffer);
            }
        }
        Next::Stay
    }
}

fn put(framebuffer: &Framebuffer, left: usize, row: usize, line: &[u8], color: Color) {
    text::draw_scaled(framebuffer, left, row * ROW_HEIGHT, 1, line, color);
}

/// Draws a line with its code between backticks coloured, returning whether it ends in code.
fn code_line(framebuffer: &Framebuffer, left: usize, row: usize, line: &[u8], in_code: bool) -> bool {
    let mut left = left;
    let mut pieces = spans(line, in_code);
    for piece in pieces.by_ref() {
        put(framebuffer, left, row, piece.text, if piece.code { CODE } else { TEXT_COLOR });
        left += piece.text.len() * CELL_WIDTH;
    }
    pieces.in_code()
}
