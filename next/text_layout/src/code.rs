//! A line of text split into prose and code, where backticks mark code, as Markdown's do,
//! and aren't drawn. Code can run past the end of a wrapped line, so whether the next line
//! starts in code is carried over.

const MARK: u8 = b'`';

/// A run of a line, code or not, without its backticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span<'a> {
    pub text: &'a [u8],
    pub code: bool,
}

/// The spans of `line`, which starts in code if `in_code`.
pub fn spans(line: &[u8], in_code: bool) -> Spans<'_> {
    Spans { rest: line, in_code }
}

pub struct Spans<'a> {
    rest: &'a [u8],
    in_code: bool,
}

impl Spans<'_> {
    /// Whether what follows is code: once the line's done, whether the next starts in it.
    pub fn in_code(&self) -> bool {
        self.in_code
    }
}

impl<'a> Iterator for Spans<'a> {
    type Item = Span<'a>;

    fn next(&mut self) -> Option<Span<'a>> {
        loop {
            if self.rest.is_empty() {
                return None;
            }
            let end = self.rest.iter().position(|&byte| byte == MARK);
            let text = &self.rest[..end.unwrap_or(self.rest.len())];
            let code = self.in_code;
            self.rest = &self.rest[end.map_or(self.rest.len(), |end| end + 1)..];
            if end.is_some() {
                self.in_code = !self.in_code;
            }
            // Two marks together, or one at either end, leave nothing between them.
            if !text.is_empty() {
                return Some(Span { text, code });
            }
        }
    }
}
