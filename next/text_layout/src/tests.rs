use super::{Draw, Layout, INDENT, MAX_COLUMNS};

const COLUMNS: usize = 10;
const ROWS: usize = 4;

/// Carries out what a layout says on a grid of characters, as the screen would.
struct Grid {
    layout: Layout,
    cells: [[u8; COLUMNS]; ROWS],
    /// Which rows are marked as continuing the line above.
    marked: [bool; ROWS],
}

impl Grid {
    fn new() -> Self {
        Self { layout: Layout::new(COLUMNS, ROWS), cells: [[b' '; COLUMNS]; ROWS], marked: [false; ROWS] }
    }

    fn write(&mut self, text: &str) {
        for &byte in text.as_bytes() {
            let mut cleared_row = false;
            let (cells, marked) = (&mut self.cells, &mut self.marked);
            self.layout.push(byte, &mut |draw| {
                assert!(!cleared_row, "a row clear must be the last thing a byte draws");
                match draw {
                    Draw::Glyph { column, row, byte } => cells[row][column] = byte,
                    Draw::Blank { column, row } => cells[row][column] = b' ',
                    Draw::Continued(row) => marked[row] = true,
                    Draw::ClearRow(row) => {
                        cells[row] = [b' '; COLUMNS];
                        marked[row] = false;
                        cleared_row = true;
                    }
                }
            });
        }
    }

    fn rows(&self) -> [String; ROWS] {
        self.cells.map(|row| String::from_utf8(row.to_vec()).unwrap().trim_end().to_string())
    }
}

fn written(text: &str) -> [String; ROWS] {
    let mut grid = Grid::new();
    grid.write(text);
    grid.rows()
}

fn indented(text: &str) -> String {
    format!("{}{text}", " ".repeat(INDENT))
}

#[test]
fn text_that_fits_stays_on_its_line() {
    assert_eq!(written("one two"), ["one two", "", "", ""]);
}

#[test]
fn a_word_reaching_the_edge_moves_down_whole_and_indented() {
    // "one two " is 8 columns, so "three" reaches the edge after "th".
    assert_eq!(written("one two three"), ["one two".into(), indented("three"), String::new(), String::new()]);
}

#[test]
fn a_word_ending_exactly_at_the_edge_stays_and_the_space_after_it_is_dropped() {
    assert_eq!(written("one twelve two"), ["one twelve".into(), indented("two"), String::new(), String::new()]);
}

#[test]
fn a_word_longer_than_a_line_breaks_mid_word() {
    assert_eq!(
        written("abcdefghijklmnop"),
        ["abcdefghij".into(), indented("klmnop"), String::new(), String::new()]
    );
}

#[test]
fn a_word_that_would_fill_a_continued_line_breaks_instead() {
    // "bbbbbbbb" is 8, which would fill the indented line and leave no room for "c".
    assert_eq!(
        written("a bbbbbbbbcc"),
        ["a bbbbbbbb".into(), indented("cc"), String::new(), String::new()]
    );
}

#[test]
fn a_continued_line_wraps_again_at_its_own_edge() {
    assert_eq!(
        written("one two three four five"),
        ["one two".into(), indented("three"), indented("four"), indented("five")]
    );
}

#[test]
fn a_newline_starts_an_unindented_line() {
    assert_eq!(written("one\ntwo"), ["one", "two", "", ""]);
}

#[test]
fn a_newline_right_after_a_full_line_adds_no_blank_line_or_indent() {
    assert_eq!(written("abcdefghij\nnext"), ["abcdefghij", "next", "", ""]);
}

#[test]
fn a_serial_line_ending_after_a_full_line_does_the_same() {
    assert_eq!(written("abcdefghij\r\nnext"), ["abcdefghij", "next", "", ""]);
}

#[test]
fn a_word_after_a_newline_is_not_moved_by_the_last_line() {
    // The word "word" starts its line, so reaching the edge breaks it rather than
    // moving it to where a word before the newline once was.
    assert_eq!(
        written("ab cd\nwordwordwordx"),
        ["ab cd".into(), "wordwordwo".into(), indented("rdx"), String::new()]
    );
}

#[test]
fn text_wraps_back_to_the_top_and_clears_the_row_it_reuses() {
    assert_eq!(written("1\n2\n3\n4\n5"), ["5", "2", "3", "4"]);
}

#[test]
fn a_moved_word_is_cleared_from_the_line_it_left() {
    // The row the word moves to was cleared already, but the one it left wasn't.
    let mut grid = Grid::new();
    grid.write("aaaaaaa bbbbbbb");
    assert_eq!(grid.rows(), ["aaaaaaa".into(), indented("bbbbbbb"), String::new(), String::new()]);
}

#[test]
fn a_carriage_return_goes_back_to_the_start_of_the_line() {
    assert_eq!(written("abc\rx"), ["xbc", "", "", ""]);
}

/// Draws nothing, for checking a layout's own limits.
fn push_all(layout: &mut Layout, bytes: impl IntoIterator<Item = u8>) {
    for byte in bytes {
        layout.push(byte, &mut |_| {});
    }
}

#[test]
fn a_newline_ends_the_word_however_wide_the_grid() {
    let mut layout = Layout::new(MAX_COLUMNS, ROWS);
    let long_word = || core::iter::repeat_n(b'a', MAX_COLUMNS - 1);
    push_all(&mut layout, long_word().chain([b'\n']).chain(long_word()).chain(long_word()));
}

#[test]
fn a_carriage_return_ends_the_word_however_wide_the_grid() {
    let mut layout = Layout::new(MAX_COLUMNS, ROWS);
    let long_word = || core::iter::repeat_n(b'a', MAX_COLUMNS - 1);
    push_all(&mut layout, long_word().chain([b'\r']).chain(long_word()).chain(long_word()));
}

fn marked(text: &str) -> [bool; ROWS] {
    let mut grid = Grid::new();
    grid.write(text);
    grid.marked
}

#[test]
fn a_continued_line_is_marked_and_a_new_one_isnt() {
    // "one" on a line of its own, then a line that wraps once.
    assert_eq!(marked("one\ntwo three four"), [false, false, true, false]);
}

#[test]
fn a_line_that_starts_with_spaces_isnt_marked() {
    let mut grid = Grid::new();
    grid.write("one\n  two");
    assert_eq!(grid.rows()[1], indented("two"), "it looks like a continued line");
    assert_eq!(grid.marked, [false; ROWS], "but only a continued one is marked");
}

#[test]
fn a_word_moved_down_marks_its_new_row() {
    let mut grid = Grid::new();
    grid.write("aaaa bbbbbb");
    assert_eq!(grid.rows(), ["aaaa", &indented("bbbbbb")[..], "", ""].map(String::from));
    assert_eq!(grid.marked, [false, true, false, false]);
}

#[test]
fn a_word_broken_at_the_edge_marks_its_new_row() {
    let full = "x".repeat(COLUMNS);
    assert_eq!(marked(&format!("{full}y")), [false, true, false, false]);
}

#[test]
fn a_new_line_after_a_full_one_isnt_marked() {
    // A full line moves the cursor onto a continued row, which the newline makes new.
    let full = "x".repeat(COLUMNS);
    assert_eq!(marked(&format!("{full}\nnext")), [false; ROWS]);
}

#[test]
fn a_row_cleared_when_wrapping_back_to_the_top_loses_its_mark() {
    let mut grid = Grid::new();
    // Rows 0 and 1 hold a wrapped line, then rows 2 and 3, then row 0 is cleared again.
    grid.write("aaaa bbbbbb\ncccc dddddd\n");
    assert_eq!(grid.marked, [false, true, false, true]);
    grid.write("eeee ffffff");
    assert_eq!(grid.marked, [false, true, false, true], "row 0 is new, row 1 continues it");
}
