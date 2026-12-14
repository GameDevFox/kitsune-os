//! Wrapping a page of text to a width, all at once, for text that's drawn whole rather
//! than arriving a byte at a time as the console's does. Words wrap whole, breaking only a
//! word wider than a line; a newline starts a new line, so a blank one separates
//! paragraphs, and spaces starting a paragraph are kept, as they indent examples.

/// The lines of `text` at most `columns` wide, each without the spaces it wrapped at.
pub fn wrap(text: &[u8], columns: usize) -> Wrap<'_> {
    assert!(columns > 0, "a line needs a column");
    Wrap { paragraphs: text.split(|&byte| byte == b'\n'), rest: None, columns }
}

pub struct Wrap<'a> {
    paragraphs: core::slice::Split<'a, u8, fn(&u8) -> bool>,
    /// What's left of the paragraph being wrapped.
    rest: Option<&'a [u8]>,
    columns: usize,
}

impl<'a> Iterator for Wrap<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        let rest = match self.rest.take() {
            Some(rest) => rest,
            None => self.paragraphs.next()?,
        };
        if rest.len() <= self.columns {
            return Some(rest);
        }
        // The last space that fits and leaves a word before it on the line, if any.
        let first_word = rest.len() - trim_start(rest).len();
        let space = rest.get(first_word + 1..=self.columns).and_then(|after_word| after_word.iter().rposition(|&byte| byte == b' ')).map(|index| first_word + 1 + index);
        let (line, after) = match space {
            Some(index) => (trim_end(&rest[..index]), &rest[index..]),
            None => rest.split_at(self.columns),
        };
        let after = trim_start(after);
        if !after.is_empty() {
            self.rest = Some(after);
        }
        Some(line)
    }
}

fn trim_start(text: &[u8]) -> &[u8] {
    let start = text.iter().position(|&byte| byte != b' ').unwrap_or(text.len());
    &text[start..]
}

fn trim_end(text: &[u8]) -> &[u8] {
    let end = text.iter().rposition(|&byte| byte != b' ').map_or(0, |index| index + 1);
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::wrap;

    fn lines(text: &str, columns: usize) -> Vec<&str> {
        wrap(text.as_bytes(), columns).map(|line| core::str::from_utf8(line).unwrap()).collect()
    }

    #[test]
    fn text_that_fits_is_one_line() {
        assert_eq!(lines("add two", 10), ["add two"]);
        assert_eq!(lines("exactly 10", 10), ["exactly 10"]);
    }

    #[test]
    fn words_wrap_whole_at_the_last_space_that_fits() {
        assert_eq!(lines("one two three four", 9), ["one two", "three", "four"]);
        // A word ending right at the edge stays, and the space after it goes.
        assert_eq!(lines("abcd efghi jk", 10), ["abcd efghi", "jk"]);
        // Spaces in a row at the break go from both lines.
        assert_eq!(lines("one  two", 5), ["one", "two"]);
    }

    #[test]
    fn a_word_wider_than_a_line_breaks_at_the_edge() {
        assert_eq!(lines("abcdefghij kl", 4), ["abcd", "efgh", "ij", "kl"]);
    }

    #[test]
    fn newlines_start_lines_and_blank_lines_and_indents_stay() {
        assert_eq!(lines("first\n\n  add x0\nlast", 10), ["first", "", "  add x0", "last"]);
    }

    #[test]
    fn leading_spaces_alone_dont_make_an_empty_line() {
        assert_eq!(lines("    abcdefgh", 8), ["    abcd", "efgh"]);
    }
}
