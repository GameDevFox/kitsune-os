//! The system button's panel, in the bottom right corner over whatever scene is showing: its
//! help, a trigger's mode, or a question, from `actions::system`, or the same for the
//! keyboard's system key, Esc, from `actions::system_key`, in its keys. The scene waits while it
//! shows, so what's under it is kept once and put back after. It stays right of the
//! Playground's text, which draws at any time.

use actions::device::Device;
use actions::system::{Panel, Trigger, HELD_OPTIONS, NO, OPTIONS, YES};
use actions::system_key::KEY_OPTIONS;
use editor::Text;
use text_layout::wrap::wrap;
use gip::Button;

use crate::input::Action;
use crate::video::{Color, Framebuffer};
use crate::board;

/// One fewer than the help's 38 before the settings page's line, so it still fits in what
/// `board::covered_memory` keeps.
const COLUMNS: usize = 37;
/// The scene's help, a gap, what a tap does, a heading, the buttons' options, the settings
/// page, the right trigger's mode, a gap, and how to get out.
const ROWS: usize = 12;
/// The scene's help, at most, and the gap after it.
const HELP_LINES: usize = 2;
const SHORTCUTS_FROM: usize = HELP_LINES + 1;
const CELL_WIDTH: usize = 16;
const ROW_HEIGHT: usize = 30;
const BORDER: usize = 3;
/// Between the border and the text.
const PADDING: usize = 20;
/// From the screen's right and bottom edges, clear of the editor's help line.
const MARGIN_RIGHT: usize = 24;
const MARGIN_BOTTOM: usize = 60;
const WIDTH: usize = COLUMNS * CELL_WIDTH + 2 * (PADDING + BORDER);
const HEIGHT: usize = ROWS * ROW_HEIGHT + 2 * (PADDING + BORDER);
const LAST_ROW: usize = ROWS - 1;

const ACCENT: Color = 0xFFFB_923C;
const BACKGROUND: Color = 0xFF20_2020;
const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF9A_9A9A;

const _: () = assert!(WIDTH * HEIGHT <= board::COVERED_PIXELS);

/// What the panel says about the scene under it.
#[derive(Clone, Copy)]
pub struct Shown<'a> {
    /// What it's for.
    pub about: &'a [u8],
    /// Whether Aki can explain it.
    pub explains: bool,
    /// Whether a tap leaves it, which the Title screen can't.
    pub can_leave: bool,
}

/// Whether an option's on offer for a scene.
fn offered(action: Action, shown: Shown) -> bool {
    action != Action::Explain || shown.explains
}

pub struct SystemPanel {
    shown: Option<(Panel, Device)>,
}

fn place(framebuffer: &Framebuffer) -> (usize, usize) {
    (framebuffer.width.saturating_sub(WIDTH + MARGIN_RIGHT), framebuffer.height.saturating_sub(HEIGHT + MARGIN_BOTTOM))
}

fn option_name(action: Action) -> &'static str {
    match action {
        Action::MainMenu => "home: the main menu",
        Action::Diagnostics => "diagnostics",
        Action::Playground => "the Playground",
        Action::Explain => "Aki explains",
        Action::WifiSettings => "Wi-Fi",
        Action::Restart => "restart",
        _ => "?",
    }
}

/// A button's picture, as a code for `hint.rs`.
fn button_code(button: Button) -> &'static str {
    match button {
        Button::A => "{A}",
        Button::B => "{B}",
        Button::X => "{X}",
        Button::Y => "{Y}",
        _ => "?",
    }
}

fn trigger_code(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::Left => "{LT}",
        Trigger::Right => "{RT}",
    }
}

fn trigger_name(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::Left => "{LT} settings",
        Trigger::Right => "{RT} do something",
    }
}

/// A line's room: its columns, and the codes that become pictures take more bytes than
/// columns.
const LINE_BYTES: usize = 2 * COLUMNS;

fn put(framebuffer: &Framebuffer, row: usize, color: Color, line: core::fmt::Arguments) {
    let mut shown = Text::<LINE_BYTES>::new();
    let _ = core::fmt::Write::write_fmt(&mut shown, line);
    let (left, top) = place(framebuffer);
    super::hint::draw(framebuffer, left + BORDER + PADDING, top + BORDER + PADDING + row * ROW_HEIGHT, shown.as_bytes(), color);
}

/// The panel in the keyboard's keys, for Esc, which has no modes.
fn draw_for_keyboard(framebuffer: &Framebuffer, panel: Panel, shown: Shown) {
    match panel {
        Panel::Help | Panel::Mode(_) => {
            if shown.can_leave {
                put(framebuffer, SHORTCUTS_FROM, TEXT_COLOR, format_args!("Tap Esc: leave this scene"));
            }
            put(framebuffer, SHORTCUTS_FROM + 1, DIM, format_args!("Keep holding Esc, and press"));
            for (row, (letter, action)) in KEY_OPTIONS.into_iter().filter(|&(_, action)| offered(action, shown)).enumerate() {
                put(framebuffer, SHORTCUTS_FROM + 2 + row, TEXT_COLOR, format_args!("  {}  {}", char::from(letter.to_ascii_uppercase()), option_name(action)));
            }
            put(framebuffer, LAST_ROW, DIM, format_args!("Let go to carry on"));
        }
        Panel::Ask(action) => {
            put(framebuffer, 0, ACCENT, format_args!("Really {}?", option_name(action)));
            put(framebuffer, 1, TEXT_COLOR, format_args!("  Enter      yes, {}", option_name(action)));
            put(framebuffer, 2, TEXT_COLOR, format_args!("  Backspace  no"));
            put(framebuffer, LAST_ROW, DIM, format_args!("Let go of Esc to carry on"));
        }
    }
}

/// A trigger's name and its options below it, from `row`, returning the row after.
fn put_mode(framebuffer: &Framebuffer, trigger: Trigger, row: usize) -> usize {
    put(framebuffer, row, ACCENT, format_args!("{}", trigger_name(trigger)));
    let mut next = row + 1;
    for (_, button, action) in OPTIONS.into_iter().filter(|&(of, _, _)| of == trigger) {
        put(framebuffer, next, TEXT_COLOR, format_args!("  {}  {}", button_code(button), option_name(action)));
        next += 1;
    }
    next
}

impl SystemPanel {
    pub const fn new() -> Self {
        Self { shown: None }
    }

    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// Shows `panel`, keeping what's under it if nothing was showing, saying what's `shown`
    /// about the scene.
    pub fn show(&mut self, framebuffer: &Framebuffer, panel: Panel, device: Device, shown: Shown) {
        if self.shown == Some((panel, device)) {
            return;
        }
        let (left, top) = place(framebuffer);
        if self.shown.is_none() {
            for (row, pixels) in board::covered_memory().chunks_exact_mut(WIDTH).take(HEIGHT).enumerate() {
                framebuffer.get_row(left, top + row, pixels);
            }
        }
        self.shown = Some((panel, device));
        framebuffer.fill_rect(left, top, WIDTH, HEIGHT, ACCENT);
        framebuffer.fill_rect(left + BORDER, top + BORDER, WIDTH - 2 * BORDER, HEIGHT - 2 * BORDER, BACKGROUND);
        if matches!(panel, Panel::Help) {
            for (row, line) in wrap(shown.about, COLUMNS).take(HELP_LINES).enumerate() {
                put(framebuffer, row, ACCENT, format_args!("{}", core::str::from_utf8(line).unwrap_or("")));
            }
        }
        if device == Device::Keyboard {
            draw_for_keyboard(framebuffer, panel, shown);
            return;
        }
        match panel {
            Panel::Help => {
                if shown.can_leave {
                    put(framebuffer, SHORTCUTS_FROM, TEXT_COLOR, format_args!("Tap {{View}}: leave this scene"));
                }
                put(framebuffer, SHORTCUTS_FROM + 1, DIM, format_args!("Keep holding {{View}}, and press"));
                let mut next = SHORTCUTS_FROM + 2;
                for (button, action) in HELD_OPTIONS.into_iter().filter(|&(_, action)| offered(action, shown)) {
                    put(framebuffer, next, TEXT_COLOR, format_args!("  {}  {}", button_code(button), option_name(action)));
                    next += 1;
                }
                put(framebuffer, next, ACCENT, format_args!("{{LT}} settings: {{A}} Wi-Fi"));
                put_mode(framebuffer, Trigger::Right, next + 1);
                put(framebuffer, LAST_ROW, DIM, format_args!("Let go to carry on"));
            }
            Panel::Mode(trigger) => {
                put_mode(framebuffer, trigger, 0);
                put(framebuffer, LAST_ROW, DIM, format_args!("Let go of {} to carry on", trigger_code(trigger)));
            }
            Panel::Ask(action) => {
                put(framebuffer, 0, ACCENT, format_args!("Really {}?", option_name(action)));
                put(framebuffer, 1, TEXT_COLOR, format_args!("  {}  yes, {}", button_code(YES), option_name(action)));
                put(framebuffer, 2, TEXT_COLOR, format_args!("  {}  no", button_code(NO)));
                // The trigger whose option this is.
                match OPTIONS.into_iter().find(|&(_, _, option)| option == action) {
                    Some((trigger, _, _)) => put(framebuffer, LAST_ROW, DIM, format_args!("Let go of {} to carry on", trigger_code(trigger))),
                    None => put(framebuffer, LAST_ROW, DIM, format_args!("Let go of the trigger to carry on")),
                }
            }
        }
    }

    /// Puts back what was under it.
    pub fn hide(&mut self, framebuffer: &Framebuffer) {
        if self.shown.take().is_none() {
            return;
        }
        let (left, top) = place(framebuffer);
        for (row, pixels) in board::covered_memory().chunks_exact(WIDTH).take(HEIGHT).enumerate() {
            framebuffer.put_row(left, top + row, pixels.iter().copied());
        }
    }
}
