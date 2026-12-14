//! `print!` and `println!`, which `std` would normally provide.

use core::cell::UnsafeCell;
use core::fmt::{self, Write};

use hid_report::terminal::Terminal;
use network::history::History;
use protocol::{Command, Received, Receiver};

use crate::input;
use crate::{board, net, router};
use crate::text::TextScreen;
use crate::video::Framebuffer;

/// How often a print brings the whole screen up to date, so output in a long run with no
/// frames between, such as the checks', still shows as it comes. Whole, so the screen is
/// never part one moment and part another, and at most this often, so a burst of lines
/// costs one redraw rather than one each. The main loop draws what's left.
const CATCH_UP_MICROSECONDS: u32 = 50_000;
/// How much of what's been printed and echoed is kept for the Console scene: a screen's
/// worth several times over.
const HISTORY_BYTES: usize = 16 * 1024;

/// How long a packet may pause before it's given up on. A stray zero byte also looks like
/// the start of one, which shouldn't hold up typing for long.
const PACKET_TIMEOUT_MICROSECONDS: u32 = 20_000;
/// How long an Escape over serial waits for the rest of a sequence, such as an arrow's,
/// before it counts as the Escape key. A terminal sends a sequence in one go, which takes
/// well under a millisecond at the line's speed.
const ESCAPE_WAIT_MICROSECONDS: u32 = 5_000;

struct State {
    /// The screen text also goes to, once there is one.
    screen: Option<TextScreen>,
    /// Everything printed or echoed lately, from the first line of boot.
    history: History<HISTORY_BYTES>,
    /// The newest key command received that nothing has asked for yet.
    latest_command: Option<Command>,
    /// Each line has its own, so a packet arriving on one isn't broken by the other.
    receiver: Receiver,
    network_receiver: Receiver,
    /// And keys typed on each, read from the escape sequences a terminal sends.
    terminal: Terminal,
    network_terminal: Terminal,
    last_received: u32,
    /// When a print last brought the screen up to date.
    caught_up: u32,
    /// Mouse movement that nothing has asked for yet.
    mouse: (i32, i32),
}

struct Shared(UnsafeCell<State>);

// SAFETY: the kernel runs on one core with interrupts masked, so nothing can use
// this at the same time. That must change if either of those does.
unsafe impl Sync for Shared {}

static STATE: Shared = Shared(UnsafeCell::new(State {
    screen: None,
    history: History::new(),
    latest_command: None,
    receiver: Receiver::new(),
    network_receiver: Receiver::new(),
    terminal: Terminal::new(),
    network_terminal: Terminal::new(),
    last_received: 0,
    caught_up: 0,
    mouse: (0, 0),
}));

/// Where the history's bytes are, for the memory viewer's places.
pub fn history_address() -> u64 {
    state().history.as_ptr() as u64
}

fn state() -> &'static mut State {
    // SAFETY: see `Shared`, and no caller keeps this across another call to it.
    unsafe { &mut *STATE.0.get() }
}

/// From now on, everything printed also appears on this framebuffer, at most
/// `most_columns` wide, starting from the top.
pub fn attach_screen(framebuffer: Framebuffer, most_columns: usize) {
    state().screen = Some(TextScreen::new(framebuffer, most_columns));
}

/// Lays out what was printed before, so the screen ends with its newest lines and what's
/// printed next follows on. The main loop draws it.
pub fn draw_history() {
    let state = state();
    let Some(screen) = state.screen.as_mut() else { return };
    let since = state.history.since(0);
    screen.write(since.first);
    screen.write(since.second);
}

/// From now on, what's printed only goes to serial and the network, for a scene that has
/// the screen to itself.
pub fn detach_screen() {
    state().screen = None;
}

fn draw(bytes: &[u8]) {
    let state = state();
    let Some(screen) = state.screen.as_mut() else { return };
    screen.write(bytes);
    let now = board::microseconds();
    if now.wrapping_sub(state.caught_up) >= CATCH_UP_MICROSECONDS {
        while screen.draw_step() {}
        state.caught_up = now;
    }
}

fn write_all(bytes: &[u8]) {
    state().history.write(bytes);
    board::console_write(bytes);
    net::write(bytes);
    draw(bytes);
}

struct Console;

impl Write for Console {
    /// Serial terminals need `\r\n` to return to the start of the next line.
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                write_all(b"\r\n");
            }
            write_all(line.as_bytes());
        }
        Ok(())
    }
}

/// Writes to serial only, for output too long for the screen.
pub struct Serial;

impl Write for Serial {
    /// Serial terminals need `\r\n` to return to the start of the next line.
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                board::console_write(b"\r\n");
            }
            board::console_write(line.as_bytes());
        }
        Ok(())
    }
}

pub fn print_args(args: fmt::Arguments) {
    // `Console` cannot fail, so there is no error to handle.
    let _ = Console.write_fmt(args);
}

/// Sends a packet to the host on every line, but not to the screen. On the network it
/// goes at once, rather than waiting for the end of a line.
pub fn send_packet(packet: &[u8]) {
    board::console_write(packet);
    net::write(packet);
    net::flush();
}

/// Keeps a command for the scene to take, in place of any not taken yet.
pub fn give_command(command: Command) {
    state().latest_command = Some(command);
}

/// Returns the newest command received since this was last called, if any.
pub fn take_command() -> Option<Command> {
    state().latest_command.take()
}

/// Returns the mouse movement received since this was last called.
pub fn take_mouse() -> (i32, i32) {
    core::mem::take(&mut state().mouse)
}

/// Types a key from a keyboard, as if it had come over serial: echoed back and drawn.
pub fn type_key(byte: u8) {
    echo(byte);
}

/// Moves the cursor by a mouse's movement, as the host's mouse packets do.
pub fn move_mouse(dx: i32, dy: i32) {
    let state = state();
    state.mouse.0 = state.mouse.0.saturating_add(dx);
    state.mouse.1 = state.mouse.1.saturating_add(dy);
}

/// Where input came from.
#[derive(Clone, Copy)]
enum Line {
    Serial,
    Network,
}

fn receive(byte: u8, line: Line) {
    let state = state();
    let (receiver, terminal) = match line {
        Line::Serial => {
            state.last_received = board::microseconds();
            (&mut state.receiver, &mut state.terminal)
        }
        // A datagram holds whole packets, so these never stall partway.
        Line::Network => (&mut state.network_receiver, &mut state.network_terminal),
    };
    match receiver.push(byte) {
        // The active scene decides what typing does, such as echoing it.
        Received::Character(character) => {
            for key in terminal.push(character).into_iter().flatten() {
                input::push_key(key);
            }
        }
        Received::Absorbed => {}
        Received::Message(message) => router::route(message),
    }
}

fn abandon_stalled_packet() {
    let state = state();
    let quiet = board::microseconds().wrapping_sub(state.last_received);
    if state.receiver.in_packet() && quiet > PACKET_TIMEOUT_MICROSECONDS {
        state.receiver.abandon();
    }
    if state.terminal.waiting() && quiet > ESCAPE_WAIT_MICROSECONDS {
        push_flushed(&mut state.terminal);
    }
}

/// Hands on an Escape that nothing followed, as the Escape key.
fn push_flushed(terminal: &mut Terminal) {
    if let Some(key) = terminal.flush() {
        input::push_key(key);
    }
}

fn echo(byte: u8) {
    let bytes: &[u8] = match byte {
        // Enter starts a new line, whichever line ending it was sent as.
        b'\r' | b'\n' => b"\r\n",
        _ => &[byte],
    };
    state().history.write(bytes);
    board::console_write(bytes);
    net::write(bytes);
    // Laid out now, and drawn by the main loop.
    if let Some(screen) = state().screen.as_mut() {
        screen.write(bytes);
    }
}

/// Echoes whatever has arrived and draws what of the screen has changed, without
/// blocking on input. Drawing takes far longer than receiving, so the UART is emptied
/// again between rows, as its small FIFO would otherwise overflow and lose bytes. The
/// screen can lag behind during a burst, and then draws only where it ends up.
pub fn echo_pending_input() {
    let mut datagram = [0; net::MAX_INPUT_BYTES];
    loop {
        while let Some(byte) = board::console_try_read() {
            receive(byte, Line::Serial);
        }
        while let Some(length) = net::receive(&mut datagram) {
            for &byte in &datagram[..length] {
                receive(byte, Line::Network);
            }
            // A datagram holds whatever was typed in one go, so nothing more of a
            // sequence is coming.
            push_flushed(&mut state().network_terminal);
        }
        abandon_stalled_packet();
        if state().screen.as_mut().is_some_and(TextScreen::draw_step) {
            continue;
        }
        // Echoed typing goes out now rather than waiting for a newline.
        net::flush();
        return;
    }
}

macro_rules! print {
    ($($arg:tt)*) => {
        $crate::console::print_args(format_args!($($arg)*))
    };
}

macro_rules! println {
    () => {
        print!("\n")
    };
    ($($arg:tt)*) => {{
        print!($($arg)*);
        print!("\n");
    }};
}
