//! Where a document's words go on a grid of character cells.

use crate::{Document, Piece};

/// A byte of a word, and where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    /// The piece it's part of, by its place in the document.
    pub piece: usize,
    pub line: usize,
    pub column: usize,
    pub byte: u8,
}

/// Lays the document out on a grid `columns` wide, handing each byte of each word to
/// `each`, and returns how many lines it takes. A word goes on the next line if it won't fit
/// on this one; one longer than a line breaks where it reaches the edge.
pub fn lay_out(document: &Document, columns: usize, mut each: impl FnMut(Cell)) -> usize {
    let (mut line, mut column) = (0, 0);
    for (index, piece) in document.pieces().enumerate() {
        if piece == Piece::Newline {
            (line, column) = (line + 1, 0);
            continue;
        }
        let length = piece.bytes().count();
        if column > 0 && column + 1 + length > columns {
            (line, column) = (line + 1, 0);
        } else if column > 0 {
            column += 1;
        }
        for byte in piece.bytes() {
            if column == columns {
                (line, column) = (line + 1, 0);
            }
            each(Cell { piece: index, line, column, byte });
            column += 1;
        }
    }
    line + 1
}

/// Hands `each` where each word starts: its piece, line and column. Returns how many lines
/// the document takes.
pub fn starts(document: &Document, columns: usize, mut each: impl FnMut(usize, usize, usize)) -> usize {
    let mut last = None;
    lay_out(document, columns, |cell| {
        if last != Some(cell.piece) {
            last = Some(cell.piece);
            each(cell.piece, cell.line, cell.column);
        }
    })
}
