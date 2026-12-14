//! Just enough HTTP/1.1 to serve the control page in `docs/vision.md`: reading a request's
//! first line once all its headers have arrived, and writing a response's header. Every
//! response closes its connection, so nothing here tracks one across requests.

use core::fmt::Write;

/// The most a request's line and headers may take. A browser's are well under this.
pub const MAX_REQUEST_BYTES: usize = 2048;
/// Ends the headers.
const END_OF_HEADERS: &[u8] = b"\r\n\r\n";
const LINE_END: &[u8] = b"\r\n";
const VERSION_PREFIX: &str = "HTTP/1.";

/// What a request asks for, once it can be told.
#[derive(Debug, PartialEq, Eq)]
pub enum Request<'a> {
    /// Its headers haven't all arrived.
    Incomplete,
    Get { path: &'a str },
    /// Well formed, but a method other than GET.
    OtherMethod,
    /// Not a request line this understands.
    Bad,
}

/// Reads `bytes`, everything received on a connection so far.
pub fn request(bytes: &[u8]) -> Request<'_> {
    if !bytes.windows(END_OF_HEADERS.len()).any(|window| window == END_OF_HEADERS) {
        return Request::Incomplete;
    }
    let line_end = bytes.windows(LINE_END.len()).position(|window| window == LINE_END).unwrap_or(bytes.len());
    let Ok(line) = core::str::from_utf8(&bytes[..line_end]) else { return Request::Bad };
    let mut parts = line.split(' ');
    let (Some(method), Some(target), Some(version), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
        return Request::Bad;
    };
    if !version.starts_with(VERSION_PREFIX) || !target.starts_with('/') || method.is_empty() {
        return Request::Bad;
    }
    match method {
        "GET" => Request::Get { path: target },
        _ => Request::OtherMethod,
    }
}

/// The value of the header called `name`, ignoring case, in a whole request's `bytes`.
pub fn header<'a>(bytes: &'a [u8], name: &str) -> Option<&'a str> {
    let text = core::str::from_utf8(bytes).ok()?;
    let headers = text.split("\r\n").skip(1).take_while(|line| !line.is_empty());
    headers.filter_map(|line| line.split_once(':')).find(|(field, _)| field.trim().eq_ignore_ascii_case(name)).map(|(_, value)| value.trim())
}

/// A request's target without its query or fragment: the path of the file it names.
pub fn path_of(target: &str) -> &str {
    target.split(['?', '#']).next().unwrap_or(target)
}

/// The bytes `path` stands for, with each `%` and two hex digits made the byte they
/// encode, as RFC 3986 percent-encoding does, into the start of `out`. Returns how many,
/// or `None` if a `%` isn't followed by two hex digits, or `out` is too short.
pub fn percent_decode(path: &str, out: &mut [u8]) -> Option<usize> {
    let bytes = path.as_bytes();
    let (mut from, mut length) = (0, 0);
    while from < bytes.len() {
        let byte = if bytes[from] == b'%' {
            let digits = core::str::from_utf8(bytes.get(from + 1..from + 3)?).ok()?;
            from += 3;
            // `from_str_radix` would take a sign too.
            digits.bytes().all(|digit| digit.is_ascii_hexdigit()).then_some(())?;
            u8::from_str_radix(digits, HEX).ok()?
        } else {
            from += 1;
            bytes[from - 1]
        };
        *out.get_mut(length)? = byte;
        length += 1;
    }
    Some(length)
}

const HEX: u32 = 16;

/// What to call a file in `Content-Type`, by its extension. Anything unknown is bytes.
pub fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("txt") => "text/plain; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    BadRequest,
    NotFound,
    MethodNotAllowed,
    HeadersTooLarge,
}

impl Status {
    fn line(self) -> &'static str {
        match self {
            Status::Ok => "200 OK",
            Status::BadRequest => "400 Bad Request",
            Status::NotFound => "404 Not Found",
            Status::MethodNotAllowed => "405 Method Not Allowed",
            Status::HeadersTooLarge => "431 Request Header Fields Too Large",
        }
    }
}

/// Writes into a slice, failing once it's full.
struct Into<'a> {
    buffer: &'a mut [u8],
    length: usize,
}

impl Write for Into<'_> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        let end = self.length + text.len();
        self.buffer.get_mut(self.length..end).ok_or(core::fmt::Error)?.copy_from_slice(text.as_bytes());
        self.length = end;
        Ok(())
    }
}

/// Writes a response's header for a body of `length` bytes into `out`, and returns how
/// much it took, or `None` if it doesn't fit. The connection closes after the body.
pub fn response_header(status: Status, content_type: &str, length: usize, out: &mut [u8]) -> Option<usize> {
    let mut into = Into { buffer: out, length: 0 };
    write!(
        into,
        "HTTP/1.1 {}\r\nContent-Type: {content_type}\r\nContent-Length: {length}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status.line()
    )
    .ok()?;
    Some(into.length)
}
