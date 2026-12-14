//! What scenes respond to: actions, not keys or buttons, so a keyboard and a game
//! controller do the same things, the user's rule of 2026-12-09 ("Keyboard and controller
//! parity" in `CLAUDE.md`). One table maps keys to actions and another buttons, as Godot's
//! input map does, and `tests/parity.rs` checks every action has a way on each device, or a
//! written reason why not.
#![cfg_attr(not(test), no_std)]

pub mod codes;
pub mod device;
pub mod digits;
pub mod letters;
pub mod number;
pub mod pad;
pub mod stick;
pub mod system;
pub mod system_key;
pub mod wild;

use gip::Button;
use hid_report::keyboard::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    /// Enter, or a controller's A.
    Confirm,
    /// One step back within a scene: out of an edit, or erasing what was typed. A page
    /// only for reading closes on it. Backspace, or B.
    Back,
    /// Leaves the scene, back to the one below: Escape, or a tap of View.
    Leave,
    /// Delete, or X, but where X starts a number.
    Delete,
    PageUp,
    PageDown,
    Home,
    End,
    /// Runs the program: F5, or a controller's Menu, its start button.
    Run,
    /// Opens the reference page for the instruction in view: `?`, or Y.
    LookUp,
    /// Triggers one of the scene's things, by its code's number: select mode's, in `codes`.
    /// What that does is up to the scene.
    Trigger(u8),
    /// Does one of the scene's commands, by its code's number: command mode's, in `codes`.
    Command(u8),
    /// Starts entering the number in view a hex digit at a time: X, where there is one. See
    /// `digits`.
    EnterNumber,
    /// Makes room for another digit of a number being entered in decimal, starting it before
    /// any's entered: the right trigger. See `number::decimal`.
    MoreDigits,
    /// Takes that room back: the left trigger.
    FewerDigits,
    /// The system button's options, in `system`, which the main loop carries out.
    MainMenu,
    /// Opens the console and runs the checks.
    Diagnostics,
    /// Opens the Playground.
    Playground,
    /// Has Aki explain the scene at length, where it has an explanation.
    Explain,
    /// Opens the Wi-Fi settings, the first on the system menu's settings page.
    WifiSettings,
    Restart,
    /// A key or button that stands for nothing else, so that "press any button" means any.
    Unmapped,
    /// A character typed. A controller gives only hex digits and `-`, while it's entering a
    /// number.
    Char(u8),
    /// Puts something before what's selected: Insert. In the word editor, X does the same.
    Insert,
    /// Changes what's selected in place: F2. In the word editor, Y does the same.
    Edit,
    /// Cycles what's selected through lower, Capitalized and UPPER case: F3, as Shift+F3 is
    /// Word's, though keys here have no Shift. In the word editor, RB does the same.
    ChangeCase,
}

impl Action {
    /// Whether this is for the main loop rather than the scene.
    pub fn is_system(self) -> bool {
        matches!(self, Action::MainMenu | Action::Diagnostics | Action::Playground | Action::Explain | Action::WifiSettings | Action::Restart)
    }

    /// The character this types, where typing is text, such as the console: `?` is typed
    /// as a character there, though elsewhere it looks up.
    pub fn typed(self) -> Option<u8> {
        match self {
            Action::Char(byte) => Some(byte),
            Action::LookUp => Some(LOOK_UP_CHARACTER),
            _ => None,
        }
    }
}

const LOOK_UP_CHARACTER: u8 = b'?';

/// The action a key stands for, if any.
pub fn from_key(key: Key) -> Option<Action> {
    Some(match key {
        Key::Char(LOOK_UP_CHARACTER) => Action::LookUp,
        Key::Char(byte) => Action::Char(byte),
        Key::Enter => Action::Confirm,
        Key::Escape => Action::Leave,
        Key::Backspace => Action::Back,
        Key::Delete => Action::Delete,
        Key::Up => Action::Up,
        Key::Down => Action::Down,
        Key::Left => Action::Left,
        Key::Right => Action::Right,
        Key::PageUp => Action::PageUp,
        Key::PageDown => Action::PageDown,
        Key::Home => Action::Home,
        Key::End => Action::End,
        Key::F5 => Action::Run,
        Key::Insert => Action::Insert,
        Key::F2 => Action::Edit,
        Key::F3 => Action::ChangeCase,
        Key::Tab => return None,
    })
}

/// What pressing a key does: what it stands for, or `Unmapped`.
pub fn key_pressed(key: Key) -> Action {
    from_key(key).unwrap_or(Action::Unmapped)
}

/// What pressing a controller's button does: what it stands for, or `Unmapped`. The Xbox
/// button does nothing at all, the user's choice, as it's the controller's power button.
pub fn button_pressed(button: Button) -> Option<Action> {
    from_button(button).or((button != Button::Guide).then_some(Action::Unmapped))
}

/// The action a controller's button stands for, when pressed, if any. The bumpers belong
/// to the wheel, which reads them itself.
pub fn from_button(button: Button) -> Option<Action> {
    Some(match button {
        Button::Up => Action::Up,
        Button::Down => Action::Down,
        Button::Left => Action::Left,
        Button::Right => Action::Right,
        Button::A => Action::Confirm,
        Button::Menu => Action::Run,
        Button::B => Action::Back,
        Button::X => Action::Delete,
        Button::Y => Action::LookUp,
        // The system button: a tap, which `system` tells from a hold when it's let go.
        Button::View => Action::Leave,
        Button::LeftBumper | Button::RightBumper | Button::LeftStick | Button::RightStick | Button::Guide | Button::Share => return None,
    })
}

