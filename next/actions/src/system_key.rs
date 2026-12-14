//! The keyboard's system key, Esc, which is to a keyboard what View is to a controller: see
//! "Teaching it, and help where you are" in `docs/vision.md`. A tap leaves the scene. Held,
//! it shows the same panel, and a key chooses at once: H goes home, P to the Playground, ?
//! has Aki explain the scene, W opens the Wi-Fi settings, and R asks before restarting. A key with no release to tell, such as one typed over
//! serial, is a tap.

use hid_report::keyboard::Key;

use crate::system::{Panel, TAP_MICROSECONDS};
use crate::Action;

/// What a letter chooses while Esc is held, by its lowercase.
pub const KEY_OPTIONS: [(u8, Action); 5] = [(b'h', Action::MainMenu), (b'p', Action::Playground), (b'?', Action::Explain), (b'w', Action::WifiSettings), (b'r', Action::Restart)];

/// What answers when an option asks first.
pub const YES: Key = Key::Enter;
pub const NO: Key = Key::Backspace;

/// Where the system key has got to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyState {
    #[default]
    Idle,
    /// Esc is held, since this time, or `None` if letting go no longer leaves.
    Held { tap_since: Option<u64> },
    /// Whether to really do this, for as long as Esc is held.
    Asking(Action),
    /// Something's been chosen, and Esc is still held: letting go does nothing, and other
    /// keys are the scene's again.
    Chosen,
}

/// What a key pressed comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// The scene's, as if there were no system key.
    Scene,
    /// The system's, asking for this, if anything.
    System(Option<Action>),
}

fn option(key: Key) -> Option<Action> {
    let Key::Char(byte) = key else { return None };
    KEY_OPTIONS.iter().find(|&&(letter, _)| letter == byte.to_ascii_lowercase()).map(|&(_, action)| action)
}

impl KeyState {
    /// Whether the keyboard is the system's rather than the scene's.
    pub fn active(self) -> bool {
        matches!(self, KeyState::Held { .. } | KeyState::Asking(_))
    }

    pub fn panel(self, now: u64) -> Option<Panel> {
        match self {
            KeyState::Held { tap_since: Some(since) } if now.saturating_sub(since) < TAP_MICROSECONDS => None,
            KeyState::Held { .. } => Some(Panel::Help),
            KeyState::Asking(action) => Some(Panel::Ask(action)),
            KeyState::Idle | KeyState::Chosen => None,
        }
    }

    /// Takes in `key` pressed at `now`, in microseconds.
    pub fn press(&mut self, key: Key, now: u64) -> Pressed {
        match *self {
            KeyState::Idle | KeyState::Chosen if key == Key::Escape => {
                *self = KeyState::Held { tap_since: Some(now) };
                Pressed::System(None)
            }
            KeyState::Idle | KeyState::Chosen => Pressed::Scene,
            KeyState::Held { .. } => {
                let chosen = option(key);
                *self = match chosen {
                    Some(Action::Restart) => KeyState::Asking(Action::Restart),
                    Some(_) => KeyState::Chosen,
                    // Anything else means it isn't a tap, and shows the help at once.
                    None => KeyState::Held { tap_since: None },
                };
                Pressed::System(chosen.filter(|&action| action != Action::Restart))
            }
            KeyState::Asking(action) => {
                let answer = match key {
                    YES => Some(true),
                    NO => Some(false),
                    _ => None,
                };
                if let Some(yes) = answer {
                    *self = KeyState::Chosen;
                    return Pressed::System(yes.then_some(action));
                }
                Pressed::System(None)
            }
        }
    }

    /// Takes in `key` let go at `now`, returning what that asks for.
    pub fn release(&mut self, key: Key, now: u64) -> Option<Action> {
        if key != Key::Escape {
            return None;
        }
        let was = core::mem::take(self);
        match was {
            KeyState::Held { tap_since: Some(since) } => (now.saturating_sub(since) < TAP_MICROSECONDS).then_some(Action::Leave),
            _ => None,
        }
    }

    /// `key` pressed and let go at once, as from a source that can't tell its release.
    pub fn tap(&mut self, key: Key, now: u64) -> (Pressed, Option<Action>) {
        let pressed = self.press(key, now);
        (pressed, self.release(key, now))
    }
}
