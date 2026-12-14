//! The control page `docs/vision.md` describes, served over HTTP on port 80 through
//! smoltcp's TCP. Its files are `web/pi/`, which `scripts/make-assets.py` bundles into a slot
//! of the image region, and which reach here from the card at boot, or with new images. Each
//! connection answers one request, then closes and listens again, so `network::http` needn't
//! track any across requests. A file bigger than a connection's send buffer goes a piece at
//! a time, as room is made.
//!
//! `/files` lists TaigaFS's files, and `/files/<name>` sends one, read from the card a few
//! blocks at a time as the connection makes room, as a file can be bigger than any buffer.
//!
//! A request for `CONSOLE_PATH` that asks to upgrade becomes a WebSocket instead, which stays
//! open: it sends the console's history and then whatever's new, as binary frames, and what
//! the page sends is console input, as if typed over serial.

use core::ptr::addr_of_mut;

use network::bundle;
use network::history::History;
use network::http::{self, Request, Status, MAX_REQUEST_BYTES};
use network::websocket::{self, Received};
use smoltcp::iface::{SocketHandle, SocketSet};
use smoltcp::socket::tcp;

use crate::taiga;

pub const PORT: u16 = 80;
/// Connections served at once. A browser opens up to 6 to one host, and smoltcp has no
/// queue of connections waiting, so one more than there are sockets is turned away: with
/// 4, half of 8 requests at once failed.
pub const CONNECTIONS: usize = 8;
const SEND_BYTES: usize = 4096;
/// Room for a response's header, which `network::http` writes.
const HEADER_BYTES: usize = 256;
const INDEX: &str = "/index.html";
/// Where the page connects for the console.
const CONSOLE_PATH: &str = "/console";
/// The console's output kept for pages, so one connecting late sees the boot.
pub const CONSOLE_HISTORY_BYTES: usize = 16 * 1024;
pub type Console = History<CONSOLE_HISTORY_BYTES>;
/// The longest header of a frame this sends, whose payload fits in two length bytes.
const SHORT_FRAME_HEADER_BYTES: usize = 4;
/// The status a close frame gives for an ordinary ending.
const NORMAL_CLOSURE: u16 = 1000;
/// A pong carries its ping's payload, which RFC 6455 keeps to 125 bytes.
const MAX_CONTROL_PAYLOAD: usize = 125;

/// What `/` gives while there's no page from the card, such as with images from before it.
const NO_PAGE: &str = "<!doctype html>\n<html lang=\"en\">\n<head><meta charset=\"utf-8\"><title>Kitsune OS</title></head>\n<body style=\"background:#111;color:#eee;font-family:sans-serif\">\n<h1>Kitsune OS</h1>\n<p>Hello from the Pi itself, over its own TCP. The card's images have no page in them yet.</p>\n</body>\n</html>\n";
const NOT_FOUND: &str = "Nothing here.\n";
/// Where TaigaFS's files are listed, and each found under, by name.
const FILES_PATH: &str = "/files";
const BYTES: &str = "application/octet-stream";
/// Blocks read from the card at once for a file being sent: as much as the send buffer
/// holds.
const FILE_CHUNK_BLOCKS: usize = SEND_BYTES / BLOCK_BYTES;
const BLOCK_BYTES: usize = 512;
const PLAIN_TEXT: &str = "text/plain; charset=utf-8";
const HTML: &str = "text/html; charset=utf-8";

/// Where a connection has got to.
enum Stage {
    /// Gathering the request, so far `length` bytes of it.
    Reading { length: usize },
    /// Sending the answer's body, after its header.
    Sending { body: &'static [u8], sent: usize },
    /// Sending a file from the card, from `card_block`, with `left` bytes still to go.
    Streaming { card_block: u32, left: usize },
    /// A WebSocket for the console: sent everything before `position`, and holding `length`
    /// bytes of frames from the page not yet taken in.
    Console { position: u64, length: usize },
    /// Answered, and waiting for the connection to finish closing.
    Closing,
}

struct Connection {
    socket: SocketHandle,
    /// The request, and then, for a WebSocket, frames from the page.
    request: [u8; MAX_REQUEST_BYTES],
    stage: Stage,
}

pub struct Server {
    connections: [Connection; CONNECTIONS],
    /// The page's files, as `network::bundle` packs them, once the card has given them.
    pub page: Option<&'static [u8]>,
    /// Requests answered since boot.
    pub served: u32,
}

// Each connection's buffers, for as long as the kernel runs. Only `Server::new` takes them.
static mut RECEIVE: [[u8; MAX_REQUEST_BYTES]; CONNECTIONS] = [[0; MAX_REQUEST_BYTES]; CONNECTIONS];
static mut SEND: [[u8; SEND_BYTES]; CONNECTIONS] = [[0; SEND_BYTES]; CONNECTIONS];

/// An answer's body: bytes in memory, or a file on the card.
enum Body {
    Memory(&'static [u8]),
    Card(taiga::Found),
}

impl Body {
    fn len(&self) -> usize {
        match self {
            Body::Memory(bytes) => bytes.len(),
            Body::Card(file) => file.length,
        }
    }
}

// The listing of files, rebuilt for each request for it. Two pages asking at once share
// it, which only matters if a file changes between them.
static mut LISTING: [u8; taiga::LISTING_BYTES] = [0; taiga::LISTING_BYTES];

/// What a request is answered with, from `page` and TaigaFS: its status, the type of its
/// body, and the body.
fn answer(page: Option<&'static [u8]>, request: Request) -> (Status, &'static str, Body) {
    let path = match request {
        Request::Get { path } => http::path_of(path),
        Request::Incomplete => return (Status::HeadersTooLarge, PLAIN_TEXT, Body::Memory(b"")),
        Request::OtherMethod => return (Status::MethodNotAllowed, PLAIN_TEXT, Body::Memory(b"")),
        Request::Bad => return (Status::BadRequest, PLAIN_TEXT, Body::Memory(b"")),
    };
    let not_found = (Status::NotFound, PLAIN_TEXT, Body::Memory(NOT_FOUND.as_bytes()));
    if path == FILES_PATH || path == "/files/" {
        // SAFETY: only this touches it, and the kernel runs on one core.
        let listing = unsafe { &mut *addr_of_mut!(LISTING) };
        let length = taiga::listing(listing);
        return (Status::Ok, PLAIN_TEXT, Body::Memory(&listing[..length]));
    }
    if let Some(encoded) = path.strip_prefix("/files/") {
        let mut name = [0; taigafs::NAME_BYTES];
        let found = http::percent_decode(encoded, &mut name).and_then(|length| taiga::find(&name[..length]));
        return match found {
            Some(file) => (Status::Ok, BYTES, Body::Card(file)),
            None => not_found,
        };
    }
    let path = if path == "/" { INDEX } else { path };
    match page.and_then(|page| bundle::find(page, path)) {
        Some(file) => (Status::Ok, http::content_type(path), Body::Memory(file)),
        None if path == INDEX && page.is_none() => (Status::Ok, HTML, Body::Memory(NO_PAGE.as_bytes())),
        None => not_found,
    }
}

/// Sends as much of a file from the card as the socket has room for, a chunk at a time,
/// returning where it's got to.
fn stream(socket: &mut tcp::Socket, mut card_block: u32, mut left: usize) -> (u32, usize) {
    let mut chunk = [0; FILE_CHUNK_BLOCKS * BLOCK_BYTES];
    while left > 0 {
        let room = (socket.send_capacity() - socket.send_queue()) / BLOCK_BYTES * BLOCK_BYTES;
        let reading = room.min(left.next_multiple_of(BLOCK_BYTES)).min(chunk.len());
        if reading == 0 {
            break;
        }
        let chunk = &mut chunk[..reading];
        if crate::board::read_blocks(card_block, chunk).is_err() {
            // Stop short, so the page sees fewer bytes than it was promised.
            println!("Web: couldn't read block {card_block} of the card, so a file stopped short.");
            socket.close();
            return (card_block, 0);
        }
        let sending = reading.min(left);
        let _ = socket.send_slice(&chunk[..sending]);
        card_block += (reading / BLOCK_BYTES) as u32;
        left -= sending;
    }
    (card_block, left)
}

/// The key of a request to upgrade the console to a WebSocket, if it is one.
fn console_upgrade<'a>(request: &Request, bytes: &'a [u8]) -> Option<&'a str> {
    let Request::Get { path } = request else { return None };
    let upgrading = http::header(bytes, "Upgrade").is_some_and(|value| value.eq_ignore_ascii_case("websocket"));
    (http::path_of(path) == CONSOLE_PATH && upgrading).then(|| http::header(bytes, "Sec-WebSocket-Key")).flatten()
}

/// Sends a whole frame, or nothing if there isn't room for all of it.
fn send_frame(socket: &mut tcp::Socket, opcode: u8, pieces: [&[u8]; 2]) -> bool {
    let length = pieces[0].len() + pieces[1].len();
    let mut header = [0; websocket::MAX_HEADER_BYTES];
    let header_length = websocket::frame_header(opcode, length, &mut header);
    if socket.send_capacity() - socket.send_queue() < header_length + length {
        return false;
    }
    for piece in [&header[..header_length], pieces[0], pieces[1]] {
        let _ = socket.send_slice(piece);
    }
    true
}

/// Sends a close frame and closes, for a WebSocket that's ending.
fn close_console(socket: &mut tcp::Socket) -> Stage {
    send_frame(socket, websocket::CLOSE, [&NORMAL_CLOSURE.to_be_bytes(), &[]]);
    socket.close();
    Stage::Closing
}

/// One step of a WebSocket for the console: takes in the page's frames, handing what it
/// typed to `input`, then sends what's new in `console`, as much as there's room for.
fn console_step(socket: &mut tcp::Socket, request: &mut [u8; MAX_REQUEST_BYTES], position: u64, length: usize, console: &Console, input: &mut dyn FnMut(&[u8])) -> Stage {
    let mut length = length;
    while socket.can_recv() && length < MAX_REQUEST_BYTES {
        match socket.recv_slice(&mut request[length..]) {
            Ok(received) if received > 0 => length += received,
            _ => break,
        }
    }
    loop {
        match websocket::receive(&mut request[..length], MAX_REQUEST_BYTES) {
            Received::Incomplete => break,
            Received::Frame { opcode, payload, consumed } => {
                match opcode {
                    websocket::TEXT | websocket::BINARY => input(&request[payload]),
                    websocket::PING if payload.len() <= MAX_CONTROL_PAYLOAD => {
                        send_frame(socket, websocket::PONG, [&request[payload], &[]]);
                    }
                    websocket::CLOSE => return close_console(socket),
                    _ => {}
                }
                request.copy_within(consumed..length, 0);
                length -= consumed;
            }
            Received::TooLong | Received::Bad => return close_console(socket),
        }
    }
    if !socket.may_send() {
        socket.close();
        return Stage::Closing;
    }
    let since = console.since(position);
    let mut position = position + since.skipped;
    let room = (socket.send_capacity() - socket.send_queue()).saturating_sub(SHORT_FRAME_HEADER_BYTES);
    let first = &since.first[..since.first.len().min(room)];
    let second = &since.second[..since.second.len().min(room - first.len())];
    if !first.is_empty() && send_frame(socket, websocket::BINARY, [first, second]) {
        position += (first.len() + second.len()) as u64;
    }
    Stage::Console { position, length }
}

impl Server {
    /// Adds its sockets to `sockets`, listening. Call it once.
    pub fn new(sockets: &mut SocketSet<'static>) -> Self {
        // SAFETY: called once, at boot, so nothing else holds these.
        let (receive, send) = unsafe { (&mut *addr_of_mut!(RECEIVE), &mut *addr_of_mut!(SEND)) };
        let mut handles = receive.iter_mut().zip(send.iter_mut()).map(|(receive, send)| {
            let mut socket = tcp::Socket::new(tcp::SocketBuffer::new(&mut receive[..]), tcp::SocketBuffer::new(&mut send[..]));
            socket.listen(PORT).expect("a new socket can listen");
            sockets.add(socket)
        });
        let connections = core::array::from_fn(|_| Connection {
            socket: handles.next().expect("a socket for each connection"),
            request: [0; MAX_REQUEST_BYTES],
            stage: Stage::Reading { length: 0 },
        });
        Self { connections, page: None, served: 0 }
    }

    /// Reads what's arrived, answers each request whose headers are all in, upgrades those
    /// for the console, sends what there's room for, and listens again on connections that
    /// have closed. What a page types goes to `input`.
    pub fn poll(&mut self, sockets: &mut SocketSet<'static>, console: &Console, input: &mut dyn FnMut(&[u8])) {
        for connection in &mut self.connections {
            let socket = sockets.get_mut::<tcp::Socket>(connection.socket);
            if !socket.is_open() {
                // Closed after answering, or never connected: ready for the next.
                let _ = socket.listen(PORT);
                connection.stage = Stage::Reading { length: 0 };
                continue;
            }
            if let Stage::Reading { length } = connection.stage {
                let mut length = length;
                while socket.can_recv() && length < MAX_REQUEST_BYTES {
                    match socket.recv_slice(&mut connection.request[length..]) {
                        Ok(received) if received > 0 => length += received,
                        _ => break,
                    }
                }
                connection.stage = Stage::Reading { length };
                let bytes = &connection.request[..length];
                let request = http::request(bytes);
                if request == Request::Incomplete && length < MAX_REQUEST_BYTES {
                    continue;
                }
                let mut header = [0; HEADER_BYTES];
                // The send buffer is empty, as each connection answers once, so these fit.
                if let Some(key) = console_upgrade(&request, bytes) {
                    let header_length = websocket::upgrade_response(key, &mut header).expect("a header fits its room");
                    let _ = socket.send_slice(&header[..header_length]);
                    connection.stage = Stage::Console { position: 0, length: 0 };
                    self.served = self.served.wrapping_add(1);
                } else {
                    let (status, content_type, body) = answer(self.page, request);
                    let header_length = http::response_header(status, content_type, body.len(), &mut header).expect("a header fits its room");
                    let _ = socket.send_slice(&header[..header_length]);
                    connection.stage = match body {
                        Body::Memory(body) => Stage::Sending { body, sent: 0 },
                        Body::Card(file) => Stage::Streaming { card_block: file.card_block, left: file.length },
                    };
                }
            }
            if let Stage::Console { position, length } = connection.stage {
                connection.stage = console_step(socket, &mut connection.request, position, length, console, input);
            }
            if let Stage::Streaming { card_block, left } = connection.stage {
                let (card_block, left) = stream(socket, card_block, left);
                connection.stage = Stage::Streaming { card_block, left };
                if left == 0 || !socket.may_send() {
                    socket.close();
                    connection.stage = Stage::Closing;
                    self.served = self.served.wrapping_add(1);
                }
            }
            if let Stage::Sending { body, sent } = &mut connection.stage {
                while *sent < body.len() {
                    match socket.send_slice(&body[*sent..]) {
                        Ok(taken) if taken > 0 => *sent += taken,
                        _ => break,
                    }
                }
                // All sent, or the other end has stopped listening.
                if *sent == body.len() || !socket.may_send() {
                    socket.close();
                    connection.stage = Stage::Closing;
                    self.served = self.served.wrapping_add(1);
                }
            }
        }
    }
}
