//! The console's screen as characters: text from the top until every row is used, then
//! the newest at the bottom, scrolling up.

use text_layout::grid::Grid;
use text_layout::INDENT;

const COLUMNS: usize = 10;
const ROWS: usize = 4;

fn written(text: &str) -> Grid {
    let mut grid = Grid::new(COLUMNS, ROWS);
    text.bytes().for_each(|byte| grid.push(byte));
    grid
}

/// Each row of the screen from the top, without its trailing spaces.
fn shown(grid: &Grid) -> Vec<String> {
    (0..ROWS).map(|row| String::from_utf8(grid.row(row).to_vec()).unwrap().trim_end().to_string()).collect()
}

fn marks(grid: &Grid) -> Vec<bool> {
    (0..ROWS).map(|row| grid.continued(row)).collect()
}

#[test]
fn text_that_fits_starts_at_the_top() {
    assert_eq!(shown(&written("one\ntwo")), ["one", "two", "", ""]);
}

#[test]
fn rows_are_as_wide_as_the_grid() {
    assert!((0..ROWS).all(|row| written("one").row(row).len() == COLUMNS));
}

#[test]
fn once_every_row_is_used_the_cursor_row_is_the_bottom_one() {
    // The fourth newline needs a fifth row, so "one" scrolls off the top.
    assert_eq!(shown(&written("one\ntwo\nthree\nfour\n")), ["two", "three", "four", ""]);
}

#[test]
fn the_newest_text_is_at_the_bottom_however_much_has_scrolled() {
    let text: String = (0..23).map(|line| format!("line {line}\n")).collect::<String>() + "typed";
    assert_eq!(shown(&written(&text)), ["line 20", "line 21", "line 22", "typed"]);
}

#[test]
fn filling_the_rows_exactly_does_not_scroll() {
    assert_eq!(shown(&written("one\ntwo\nthree\nfour")), ["one", "two", "three", "four"]);
}

#[test]
fn a_continued_line_keeps_its_mark_as_it_scrolls() {
    // "aaaa bbbbbb" wraps, so its second row is marked, and two more lines scroll it up one.
    let grid = written("aaaa bbbbbb\ncc\ndd\n");
    let indented = format!("{}bbbbbb", " ".repeat(INDENT));
    assert_eq!(shown(&grid), [indented.as_str(), "cc", "dd", ""]);
    assert_eq!(marks(&grid), [true, false, false, false]);
}

#[test]
fn a_word_moved_down_at_the_bottom_scrolls_the_screen() {
    let grid = written("one\ntwo\nthree\nfour fiveish");
    let indented = format!("{}fiveish", " ".repeat(INDENT));
    assert_eq!(shown(&grid), ["two", "three", "four", indented.as_str()]);
}

#[test]
fn a_row_reused_for_a_new_line_loses_its_mark() {
    // The wrapped line scrolls off the top, and its rows are used again for plain lines.
    let grid = written("aaaa bbbbbb\ncc\ndd\nee\nff\n");
    assert_eq!(shown(&grid), ["dd", "ee", "ff", ""]);
    assert_eq!(marks(&grid), [false; ROWS]);
}
