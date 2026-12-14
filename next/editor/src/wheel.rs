//! The wheel, "The wheel" in `docs/vision.md`: with the left bumper held, the left stick
//! picks a group of instructions and the right stick one in it, releasing the bumper
//! inserts it, as does pressing the right bumper, and B cancels. Y looks the chosen one up
//! instead. Inserting, cancelling or looking up closes it until the bumper's let go. This
//! is the map and what the sticks and buttons do to it, with nothing drawn, so it's tested
//! on the host with made-up stick positions.
//!
//! **An instruction's place never moves once given,** as the gestures become muscle
//! memory: a new one goes in a gap.

// The stick's geometry is the actions crate's, as the right stick's actions outside the
// wheel use it too.
pub use actions::stick::{direction, Direction, DIRECTIONS};

/// The longest a group's name may be, to fit on the wheel as drawn.
pub const NAME_MOST: usize = 10;

/// A group of instructions, by mnemonic, in the directions of the right stick.
pub struct Group {
    pub name: &'static str,
    pub items: [Option<&'static str>; 8],
}

pub(crate) const fn group(name: &'static str, items: [Option<&'static str>; 8]) -> Option<Group> {
    Some(Group { name, items })
}

/// The map, in `DIRECTIONS`' order for the left stick, then the right. A draft for the
/// user to rearrange, 2026-12-08: opposites face each other, and the flag-setting forms
/// sit above the ones that don't. The empty places are for what's to come, such as the
/// other logic operations, multiplying, and loading pairs.
pub const GROUPS: [Option<Group>; 8] = [
    // Up: memory, loading up and storing down.
    group("memory", [Some("ldr"), None, None, None, Some("str"), None, None, None]),
    // Up-right: branches on a register, zero to the left and not to the right.
    group("test zero", [None, None, Some("cbnz"), None, None, None, Some("cbz"), None]),
    // Right: arithmetic, adding right and subtracting left, setting the flags above.
    group("arithmetic", [None, Some("adds"), Some("add"), None, None, None, Some("sub"), Some("subs")]),
    // Down-right: nothing yet.
    None,
    // Down: branches, always up, calling right, returning left, on a condition down.
    group("branch", [Some("b"), None, Some("bl"), None, Some("b.cond"), None, Some("ret"), None]),
    // Down-left: the system, reading left, writing right, calling the kernel up.
    group("system", [Some("svc"), None, Some("msr"), None, Some("nop"), None, Some("mrs"), None]),
    // Left: moving values, a new one up, keeping the rest down, from a register right.
    group("move", [Some("movz"), None, Some("orr"), None, Some("movk"), None, None, None]),
    // Up-left: nothing yet.
    None,
];

/// The instruction at a group's and an item's directions, if there is one.
pub fn at(group: Direction, item: Direction) -> Option<&'static str> {
    GROUPS[group as usize].as_ref()?.items[item as usize]
}

/// What the wheel is given each frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sticks {
    /// Whether the bumper that opens it is held.
    pub open: bool,
    /// Whether the button that cancels it is held.
    pub cancel: bool,
    /// Whether the button that inserts before the bumper's let go is held.
    pub confirm: bool,
    /// Whether the button that looks the chosen instruction up is held.
    pub look: bool,
    pub left: (i16, i16),
    pub right: (i16, i16),
}

/// What a frame did to the wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Unchanged,
    /// It opened, closed, or what's chosen changed: something to redraw.
    Changed,
    /// Released or confirmed on an instruction, by its mnemonic, which goes in.
    Insert(&'static str),
    /// Asked to look up the chosen instruction, by its mnemonic.
    LookUp(&'static str),
}

#[derive(Default)]
pub struct Wheel {
    open: bool,
    /// Closed while the bumper's still held, by B cancelling or RB inserting: it opens
    /// again only after the bumper's let go.
    closed: bool,
    group: Option<Direction>,
    item: Option<Direction>,
    /// Whether confirming and looking up were held last frame, so only a press counts, not
    /// a hold that began before the wheel opened.
    confirm_was: bool,
    look_was: bool,
}

impl Wheel {
    pub const fn new() -> Self {
        Self { open: false, closed: false, group: None, item: None, confirm_was: false, look_was: false }
    }

    /// Whether it's showing: open, and not closed early.
    pub fn shown(&self) -> bool {
        self.open && !self.closed
    }

    /// Closes it, until its bumper's let go of if that's `held`, as something else has the use
    /// of it.
    pub fn keep_closed(&mut self, held: bool) {
        *self = Self { open: held, closed: held, ..Self::new() };
    }

    /// The directions chosen so far.
    pub fn group(&self) -> Option<Direction> {
        self.group
    }

    pub fn item(&self) -> Option<Direction> {
        self.item
    }

    /// The instruction chosen so far, if the directions land on one.
    pub fn chosen(&self) -> Option<&'static str> {
        at(self.group?, self.item?)
    }

    pub fn step(&mut self, sticks: Sticks) -> Step {
        if !self.open {
            if !sticks.open {
                return Step::Unchanged;
            }
            // A closed wheel was reset when it closed.
            self.open = true;
            (self.confirm_was, self.look_was) = (sticks.confirm, sticks.look);
            self.latch(sticks);
            return Step::Changed;
        }
        if !sticks.open {
            let chosen = (!self.closed).then(|| self.chosen()).flatten();
            let was_shown = self.shown();
            *self = Self::new();
            return match chosen {
                Some(mnemonic) => Step::Insert(mnemonic),
                None if was_shown => Step::Changed,
                None => Step::Unchanged,
            };
        }
        if self.closed {
            return Step::Unchanged;
        }
        if sticks.cancel {
            self.closed = true;
            return Step::Changed;
        }
        let changed = self.latch(sticks);
        let confirmed = sticks.confirm && !self.confirm_was;
        let looked = sticks.look && !self.look_was;
        (self.confirm_was, self.look_was) = (sticks.confirm, sticks.look);
        if let Some(mnemonic) = self.chosen() {
            // Either closes it, as letting go of the bumper does, the user's choice.
            if confirmed {
                self.closed = true;
                return Step::Insert(mnemonic);
            }
            if looked {
                self.closed = true;
                return Step::LookUp(mnemonic);
            }
        }
        if changed {
            Step::Changed
        } else {
            Step::Unchanged
        }
    }

    /// Keeps each stick's direction if it leans, and its last one if it doesn't,
    /// returning whether either changed.
    fn latch(&mut self, sticks: Sticks) -> bool {
        let group = direction(sticks.left.0, sticks.left.1).or(self.group);
        let item = direction(sticks.right.0, sticks.right.1).or(self.item);
        let changed = (group, item) != (self.group, self.item);
        (self.group, self.item) = (group, item);
        changed
    }
}
