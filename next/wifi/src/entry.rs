//! Typing a passphrase on the wild menu alone, the user's design ("Wi-Fi settings" in
//! `docs/vision.md`): every two-button code types its character, with nothing held, RB
//! toggles capitals, and LB erases. A keyboard types its characters as they are.

use actions::wild::{WildHold, WildShown};
use gip::Button;

pub const MOST_BYTES: usize = 64;
/// WPA2's shortest passphrase.
pub const LEAST_BYTES: usize = 8;

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    bytes: [u8; MOST_BYTES],
    length: usize,
    capitals: bool,
    /// The code under way.
    code: WildHold,
}

impl Default for Entry {
    fn default() -> Self {
        Self::new()
    }
}

impl Entry {
    pub const fn new() -> Self {
        Self { bytes: [0; MOST_BYTES], length: 0, capitals: false, code: WildHold::new(0) }
    }

    pub fn passphrase(&self) -> &[u8] {
        &self.bytes[..self.length]
    }

    pub fn capitals(&self) -> bool {
        self.capitals
    }

    /// How far the code under way has got, for the chart to fade what it can't lead to.
    pub fn shown(&self) -> WildShown {
        self.code.shown()
    }

    /// Whether it's long enough to join with.
    pub fn complete(&self) -> bool {
        self.length >= LEAST_BYTES
    }

    /// One of the codes' buttons pressed: types the character its code finishes, in capitals
    /// if they're on. Others do nothing.
    pub fn press(&mut self, button: Button) {
        if let Some(character) = self.code.press(button) {
            self.typed(if self.capitals { character.to_ascii_uppercase() } else { character });
        }
    }

    /// A character typed as it is, from a keyboard, unless it's full or it isn't printable.
    pub fn typed(&mut self, character: u8) {
        if self.length < MOST_BYTES && (character == b' ' || character.is_ascii_graphic()) {
            self.bytes[self.length] = character;
            self.length += 1;
        }
    }

    /// Erases the code under way, or if there's none, the last character.
    pub fn erase(&mut self) {
        let shown = self.code.shown();
        if shown.first.is_some() || shown.third {
            self.code = WildHold::new(0);
        } else {
            self.length = self.length.saturating_sub(1);
        }
    }

    pub fn toggle_capitals(&mut self) {
        self.capitals = !self.capitals;
    }
}
