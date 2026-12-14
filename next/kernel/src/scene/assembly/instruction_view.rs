//! The editor's right-hand panel: the selected instruction up close, as `word_view` draws
//! it, with the number being typed in place of the chosen operand's value.

use core::fmt::Write;

use editor::{Editor, Mode};

use super::{ACCENT, BAD, FIRST_PROGRAM_ROW, PANEL_LEFT};
use crate::scene::word_view::{self, Forms, Shown};
use crate::video::Framebuffer;

/// The selected instruction up close, with `operand` chosen, if one is.
pub fn draw(framebuffer: &Framebuffer, editor: &Editor, chosen: Option<usize>) {
    let Some(&word) = editor.words().get(editor.selected()) else { return };
    let instead = |index: usize| {
        if chosen != Some(index) {
            return None;
        }
        let mut shown = Shown::new();
        if let Mode::Digits(entry) = editor.mode() {
            let _ = entry.number.write(&mut shown);
            return Some((shown, if entry.number.fits() { ACCENT } else { BAD }));
        }
        let (typed, fits) = editor.number()?;
        let _ = shown.write_str(core::str::from_utf8(typed).unwrap_or("?"));
        shown.push(b'_');
        Some((shown, if fits { ACCENT } else { BAD }))
    };
    let forms = editor.forms().map(|(place, count)| Forms { place, count, chosen: editor.mode() == Mode::Form });
    word_view::draw(framebuffer, PANEL_LEFT, FIRST_PROGRAM_ROW, word, chosen, forms, &instead);
}
