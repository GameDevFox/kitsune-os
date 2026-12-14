//! A stick's lean as one of eight directions, for the wheel, and the right stick's straight
//! leans as actions outside it, the user's mapping of 2026-12-09: left and right are Home
//! and End, up and down Page Up and Page Down.

use crate::Action;

/// The eight ways a stick can lean, clockwise from up, which is also their index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    UpRight,
    Right,
    DownRight,
    Down,
    DownLeft,
    Left,
    UpLeft,
}

pub const DIRECTIONS: [Direction; 8] = [
    Direction::Up,
    Direction::UpRight,
    Direction::Right,
    Direction::DownRight,
    Direction::Down,
    Direction::DownLeft,
    Direction::Left,
    Direction::UpLeft,
];

/// How near the middle a stick must come back to before it can be flicked again: a quarter.
const REST: i64 = LEAN / 2;
/// How far a stick must lean to count, as the controller's other stick uses: half way.
const LEAN: i64 = i16::MAX as i64 / 2;
/// tan 22.5°, as a fraction: the edge between a straight direction and a diagonal one.
const TAN_EIGHTH_NUMERATOR: i64 = 41_421;
const TAN_EIGHTH_DENOMINATOR: i64 = 100_000;

/// Which way a stick leans, up and right positive, or `None` inside the dead zone.
pub fn direction(x: i16, y: i16) -> Option<Direction> {
    let (x, y) = (i64::from(x), i64::from(y));
    if x * x + y * y < LEAN * LEAN {
        return None;
    }
    let (across, up) = (x.abs(), y.abs());
    // Within 22.5° of an axis is straight along it; otherwise it's a diagonal.
    let horizontal = up * TAN_EIGHTH_DENOMINATOR <= across * TAN_EIGHTH_NUMERATOR;
    let vertical = across * TAN_EIGHTH_DENOMINATOR <= up * TAN_EIGHTH_NUMERATOR;
    Some(match (horizontal, vertical, x >= 0, y >= 0) {
        (true, _, true, _) => Direction::Right,
        (true, _, false, _) => Direction::Left,
        (_, true, _, true) => Direction::Up,
        (_, true, _, false) => Direction::Down,
        (_, _, true, true) => Direction::UpRight,
        (_, _, true, false) => Direction::DownRight,
        (_, _, false, false) => Direction::DownLeft,
        (_, _, false, true) => Direction::UpLeft,
    })
}

/// The action the right stick leaning straight one way stands for. Diagonals do nothing.
pub fn from_right_stick(direction: Direction) -> Option<Action> {
    Some(match direction {
        Direction::Up => Action::PageUp,
        Direction::Down => Action::PageDown,
        Direction::Left => Action::Home,
        Direction::Right => Action::End,
        Direction::UpRight | Direction::DownRight | Direction::DownLeft | Direction::UpLeft => return None,
    })
}

/// Turns the right stick's leans into actions, one each time it newly leans a straight
/// way, as a button press is one action however long it's held.
#[derive(Default)]
pub struct RightStick {
    was: Option<Direction>,
}

impl RightStick {
    pub const fn new() -> Self {
        Self { was: None }
    }

    /// The stick's position now, up and right positive: the action it newly stands for.
    pub fn step(&mut self, x: i16, y: i16) -> Option<Action> {
        let now = direction(x, y);
        let fresh = now != self.was;
        self.was = now;
        now.filter(|_| fresh).and_then(from_right_stick)
    }
}

/// Tells flicks of a stick: one for each time it leans a straight way, and then none until
/// it's been back to the middle, so hovering at the edge or rolling around isn't several.
#[derive(Default)]
pub struct Flick {
    rested: bool,
}

impl Flick {
    pub const fn new() -> Self {
        Self { rested: false }
    }

    /// The stick's position now, up and right positive: the way it was just flicked, if any.
    pub fn step(&mut self, x: i16, y: i16) -> Option<Direction> {
        let (across, up) = (i64::from(x), i64::from(y));
        if across * across + up * up < REST * REST {
            self.rested = true;
        }
        let straight = |&direction: &Direction| matches!(direction, Direction::Up | Direction::Down | Direction::Left | Direction::Right);
        let flicked = direction(x, y).filter(straight).filter(|_| self.rested);
        self.rested &= flicked.is_none();
        flicked
    }
}
