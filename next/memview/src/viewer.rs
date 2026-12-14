//! The viewer's state, and what actions do to it: the cursor, which follows the screen, the
//! left trigger's codes for rows and then bytes, the right trigger's for settings, and entering
//! a byte or an address. "Moving around" in `docs/vision.md`.

use actions::codes::{Codes, Offers, Open, BUTTONS};
use actions::digits::Digits;
use actions::number::Number;
use actions::system::Trigger;
use actions::Action;
use editor::rows;

use crate::layout::{Geometry, Layout};
use crate::settings::{Grouping, Refresh, RowBytes, Settings, View};
use crate::{Config, Kind, Memory};

mod moving;

/// What an action did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Unchanged,
    Changed,
    /// The bytes on the screen should be read again.
    Refresh,
    Leave,
}

/// A setting on the right trigger, by its code's button, in `BUTTONS`' order: A, B, X, Y,
/// then Up for top to bottom, Down for refreshing and Left for left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Row,
    Grouping,
    View,
    Numbers,
    Vertical,
    Refresh,
    Horizontal,
}

pub const SETTINGS: [Setting; 7] = [Setting::Row, Setting::Grouping, Setting::View, Setting::Numbers, Setting::Vertical, Setting::Refresh, Setting::Horizontal];
/// The order they're drawn in, refresh last, at the user's wish on 2026-12-11. Each keeps its
/// button from `SETTINGS`, so rows stay on Up and bytes' direction on Left.
pub const SHOWN: [Setting; 7] = [Setting::Row, Setting::Grouping, Setting::View, Setting::Numbers, Setting::Vertical, Setting::Horizontal, Setting::Refresh];

/// What a trigger's second stage is for, while it's still held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    None,
    /// A row was chosen, and its bytes have codes.
    Bytes,
    /// A setting with several values was chosen, and they have codes.
    Values(Setting),
    /// Left Left showed the places to go, which have codes.
    Places,
    /// A toggle was flipped, and the settings' codes stay open while RT's held, to flip it
    /// back or flip others, the user's choice on 2026-12-11.
    Toggling,
}

/// A number being entered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    None,
    Byte(Number),
    Address(Number),
}

/// A value of a setting with several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Row(RowBytes),
    Grouping(Grouping),
    View(View),
    /// The view after the one showing, on the View setting's own button, X, so pressing it
    /// again and again goes round them.
    NextView,
}

/// The most choices a setting offers, a button each.
pub const MOST_CHOICES: usize = BUTTONS.len();
/// The most bytes on a row with codes, two buttons each.
const MOST_TARGETS: usize = BUTTONS.len() * BUTTONS.len();
/// A byte one cell wide is too narrow for a code's picture, so only every other one has one.
const NARROW_STRIDE: usize = 2;
const BYTE_LARGEST: u32 = 0xFF;

/// A place worth going to, with a name, which whoever opens the viewer can hand it, and LT's
/// Left Left lists: the user's idea on 2026-12-11. The opener finds the addresses, so they
/// follow the kernel as it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landmark {
    pub name: &'static str,
    pub address: u64,
}

impl Landmark {
    const NONE: Self = Self { name: "", address: 0 };
}

/// As many places as two-button codes have room for.
pub const MOST_LANDMARKS: usize = 32;
/// Left Left, by its buttons' places in `BUTTONS`: the direction twice, as Up Up goes to the
/// start, that `editor::rows` leaves free.
const PLACES_CODE: usize = 6;

pub struct Viewer {
    pub config: Config,
    pub settings: Settings,
    pub geometry: Geometry,
    cursor: u64,
    /// An address on the first row shown, in address order. An address rather than a row, so
    /// a change to the row's size keeps the same part of memory in view.
    top: u64,
    stage: Stage,
    entry: Entry,
    landmarks: [Landmark; MOST_LANDMARKS],
    landmark_count: usize,
}

impl Viewer {
    pub fn new(config: Config, geometry: Geometry) -> Self {
        Self::with_settings(config, Settings::default(), geometry)
    }

    pub fn with_settings(config: Config, settings: Settings, geometry: Geometry) -> Self {
        let cursor = config.start.clamp(config.range.first, config.range.end - 1);
        let mut viewer = Self { config, settings, geometry, cursor, top: cursor, stage: Stage::None, entry: Entry::None, landmarks: [Landmark::NONE; MOST_LANDMARKS], landmark_count: 0 };
        viewer.keep_in_view();
        viewer
    }

    /// Gives it places to go, leaving out any outside its range, and any past the most.
    pub fn with_landmarks(mut self, landmarks: &[Landmark]) -> Self {
        let range = self.config.range;
        let inside = landmarks.iter().filter(|landmark| (range.first..range.end).contains(&landmark.address));
        self.landmark_count = 0;
        for (slot, &landmark) in self.landmarks.iter_mut().zip(inside) {
            *slot = landmark;
            self.landmark_count += 1;
        }
        self
    }

    pub fn landmarks(&self) -> &[Landmark] {
        &self.landmarks[..self.landmark_count]
    }

    /// Left Left's code, if there are places for it to show.
    fn places_code(&self) -> Option<u8> {
        (self.landmark_count > 0).then_some((PLACES_CODE * BUTTONS.len() + PLACES_CODE) as u8)
    }

    pub fn layout(&self) -> Layout {
        Layout::new(self.settings, self.config.range, self.geometry)
    }

    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    /// The first row shown, in address order.
    pub fn top(&self) -> usize {
        self.layout().row_of(self.top)
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    pub fn entry(&self) -> Entry {
        self.entry
    }

    /// Lines of the screen with rows on them, from the top.
    pub fn showing(&self) -> usize {
        self.layout().total_rows().saturating_sub(self.top()).min(self.geometry.rows)
    }

    /// Places on a row with codes in the bytes' stage, and how far apart.
    pub fn targets(&self) -> (usize, usize) {
        let stride = if self.settings.view.width() == 1 { NARROW_STRIDE } else { 1 };
        (self.layout().bytes.div_ceil(stride).min(MOST_TARGETS), stride)
    }

    /// The values `setting` offers, a code each, and how many.
    pub fn choices(&self, setting: Setting) -> ([Option<Choice>; MOST_CHOICES], usize) {
        let mut choices = [None; MOST_CHOICES];
        let columns = self.geometry.columns;
        let mut put = |all: &mut dyn Iterator<Item = Choice>, count: usize| {
            // The smallest go first where there are too many, as the screen is wide.
            let skip = count.saturating_sub(MOST_CHOICES);
            all.skip(skip).zip(choices.iter_mut()).for_each(|(choice, slot)| *slot = Some(choice));
            count - skip
        };
        let count = match setting {
            Setting::Row => put(&mut self.settings.row_choices(columns).map(Choice::Row), self.settings.row_choices(columns).count()),
            Setting::Grouping => put(&mut self.settings.grouping_choices(columns).map(Choice::Grouping), self.settings.grouping_choices(columns).count()),
            Setting::View => {
                // A, B, Y and Up each pick one; X, the setting's own button, goes on to the next.
                let views = [Choice::View(View::Hex), Choice::View(View::Kit64), Choice::NextView, Choice::View(View::Ascii), Choice::View(View::Instructions)];
                put(&mut views.into_iter(), views.len())
            }
            _ => 0,
        };
        (choices, count)
    }

    pub fn offers(&self) -> Offers {
        let digits = if self.entry == Entry::None { Digits::None } else { Digits::Open };
        let (left, right, follow_on) = match self.stage {
            Stage::None => {
                let mut left = rows::codes(self.showing());
                if let (Codes::Two(firsts), Some(_)) = (&mut left, self.places_code()) {
                    firsts[PLACES_CODE] |= 1 << PLACES_CODE;
                }
                (left, Codes::One(SETTINGS.len()), None)
            }
            Stage::Places => (codes_for(self.landmark_count), Codes::None, Some(Trigger::Left)),
            Stage::Bytes => (codes_for(self.targets().0), Codes::None, Some(Trigger::Left)),
            Stage::Values(setting) => (Codes::None, Codes::One(self.choices(setting).1), Some(Trigger::Right)),
            Stage::Toggling => (Codes::None, Codes::One(SETTINGS.len()), Some(Trigger::Right)),
        };
        Offers { left, right, digits, follow_on }
    }

    /// The codes to draw, given those the controller reports `open` and which triggers are
    /// held. A second stage's codes reopen only with the controller's next packet, which
    /// may not come until the first code's button is let go, so they're shown while its
    /// trigger's held, without waiting.
    pub fn codes_shown(&self, open: Option<Open>, left: bool, right: bool) -> Option<Open> {
        let waiting = match self.stage {
            Stage::None => None,
            Stage::Bytes | Stage::Places => left.then_some(Trigger::Left),
            Stage::Values(_) | Stage::Toggling => right.then_some(Trigger::Right),
        };
        open.or(waiting.map(|trigger| Open { trigger, first: None }))
    }

    /// Whether the bytes should be read every frame: live, or while X is held.
    pub fn live(&self, refresh_held: bool) -> bool {
        self.settings.refresh == Refresh::Live || refresh_held
    }

    /// Ends a second stage once its trigger's let go, returning whether that changed anything.
    pub fn triggers_held(&mut self, left: bool, right: bool) -> bool {
        let over = match self.stage {
            Stage::None => false,
            Stage::Bytes | Stage::Places => !left,
            Stage::Values(_) | Stage::Toggling => !right,
        };
        if over {
            self.stage = Stage::None;
        }
        over
    }

    pub fn act(&mut self, action: Action, memory: &mut impl Memory) -> Outcome {
        match self.entry {
            Entry::Byte(number) => return self.enter_byte(action, number, memory),
            Entry::Address(number) => return self.enter_address(action, number),
            Entry::None => {}
        }
        let before = (self.cursor, self.top, self.settings, self.stage);
        match action {
            Action::Trigger(code) => self.trigger(code),
            Action::Command(code) => self.command(code),
            Action::Up | Action::Down => self.lines(if action == Action::Up { -1 } else { 1 }),
            Action::PageUp | Action::PageDown => {
                let rows = self.geometry.rows as isize;
                self.lines(if action == Action::PageUp { -rows } else { rows });
            }
            Action::Left | Action::Right => self.slots(if action == Action::Left { -1 } else { 1 }),
            Action::Home => self.go_to_edge(false),
            Action::End => self.go_to_edge(true),
            Action::Confirm if self.config.edit && memory.kind(self.cursor) == Kind::Ram => {
                self.entry = Entry::Byte(Number::new(BYTE_LARGEST.into(), false));
            }
            Action::Delete => return Outcome::Refresh,
            Action::Back => return Outcome::Leave,
            _ => return Outcome::Unchanged,
        }
        self.keep_in_view();
        if before == (self.cursor, self.top, self.settings, self.stage) && self.entry == Entry::None { Outcome::Unchanged } else { Outcome::Changed }
    }
}

/// Codes for `count` things, one button each if there are few enough, else two.
fn codes_for(count: usize) -> Codes {
    if count <= BUTTONS.len() {
        return Codes::One(count);
    }
    Codes::Two(core::array::from_fn(|first| {
        let seconds = count.saturating_sub(first * BUTTONS.len()).min(BUTTONS.len());
        ((1u16 << seconds) - 1) as u8
    }))
}
