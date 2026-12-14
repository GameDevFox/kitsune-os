//! Codes, for doing something in a press or two: while a trigger is held, what the scene
//! offers on it shows, each with its code, one button or two, and pressing that does it.
//! The left trigger is select mode, for things on the screen, and the right one command
//! mode, for what can be done. See "Trigger mode" in `docs/vision.md`. Nothing else on the
//! controller does anything meanwhile, but for the system button. The scene says which codes
//! it offers, shows them while this is open, and decides what each does.

use gip::Button;

use crate::digits::Digits;
use crate::system::{Trigger, Triggers};
use crate::Action;

/// The buttons codes are made of, by place.
pub const BUTTONS: [Button; 8] = [Button::A, Button::B, Button::X, Button::Y, Button::Up, Button::Down, Button::Left, Button::Right];

/// Which codes a trigger offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codes {
    None,
    /// One button each, for this many things, in `BUTTONS`' order. A code's number is its
    /// button's place.
    One(usize),
    /// Two buttons each: for each first button, the second buttons it can go with, a bit for
    /// each one's place. A code's number is `two`'s.
    Two([u8; BUTTONS.len()]),
}

/// The number of a code of two buttons, by their places.
pub const fn two(first: usize, second: usize) -> u8 {
    (first * BUTTONS.len() + second) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offers {
    pub left: Codes,
    pub right: Codes,
    /// While a number's being entered, neither trigger's codes open.
    pub digits: Digits,
    /// A trigger whose codes are a second stage, after one of its codes was chosen: they open
    /// while it's still held, without pulling it again, as "Conventions that have formed" in
    /// `docs/vision.md` describes. A row's code, then one for a byte in it.
    pub follow_on: Option<Trigger>,
}

impl Offers {
    pub const NONE: Offers = Offers { left: Codes::None, right: Codes::None, digits: Digits::None, follow_on: None };

    fn on(&self, trigger: Trigger) -> Codes {
        match trigger {
            Trigger::Left => self.left,
            Trigger::Right => self.right,
        }
    }
}

/// A trigger's codes showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Open {
    pub trigger: Trigger,
    /// The place of a code's first button, once it's pressed, where they have two.
    pub first: Option<usize>,
}

pub struct Chooser {
    open: Option<Open>,
}

impl Chooser {
    pub const fn new() -> Self {
        Self { open: None }
    }

    pub fn open(&self) -> Option<Open> {
        self.open
    }

    /// Takes in which triggers are pulled, and which `newly`, which opens one that offers
    /// anything. It stays open until something's chosen or it's let go, so holding on
    /// afterwards leaves the buttons to the scene, unless its codes are a follow-on.
    pub fn triggers(&mut self, pulled: Triggers, newly: Triggers, offers: &Offers) {
        let offered = |trigger: Trigger| offers.on(trigger) != Codes::None;
        self.open = self.open.filter(|open| pulled[open.trigger as usize] && offered(open.trigger)).or_else(|| {
            let opens = |trigger: Trigger| newly[trigger as usize] || offers.follow_on == Some(trigger);
            let trigger = [Trigger::Left, Trigger::Right].into_iter().find(|&trigger| pulled[trigger as usize] && opens(trigger) && offered(trigger))?;
            Some(Open { trigger, first: None })
        });
    }

    /// Takes in a press, returning what it chooses, if it finishes a code, which closes it.
    /// One that's in no code here does nothing.
    pub fn press(&mut self, button: Button, offers: &Offers) -> Option<Action> {
        let open = self.open?;
        let place = BUTTONS.iter().position(|&code| code == button)?;
        let number = match (offers.on(open.trigger), open.first) {
            (Codes::One(things), _) if place < things => place as u8,
            (Codes::Two(seconds), None) if seconds[place] != 0 => {
                self.open = Some(Open { first: Some(place), ..open });
                return None;
            }
            (Codes::Two(seconds), Some(first)) if seconds[first] & 1 << place != 0 => two(first, place),
            _ => return None,
        };
        self.open = None;
        Some(match open.trigger {
            Trigger::Left => Action::Trigger(number),
            Trigger::Right => Action::Command(number),
        })
    }
}

impl Default for Chooser {
    fn default() -> Self {
        Self::new()
    }
}
