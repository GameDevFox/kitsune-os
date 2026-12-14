//! A controller's states, as it reports them, turned into the actions newly asked for. Real
//! controllers and the protocol's virtual one both go through this, so nothing after it can
//! tell them apart. Each controller has its own, so one at rest doesn't let go of another's
//! buttons.

use gip::{Button, Buttons, Pad};

use crate::button_pressed;
use crate::codes::{Chooser, Offers, Open};
use crate::digits::{self, Digits};
use crate::letters;
use crate::stick::{Flick, RightStick};
use crate::system::{State, SystemButton};
use crate::wild::{WildHold, WildShown};
use crate::Action;

/// A controller as of its last report, for what actions can't carry.
#[derive(Clone, Copy, Debug)]
pub struct Reported {
    /// Its state, as the scene should see it.
    pub pad: Pad,
    /// Where the system button has got to.
    pub system: State,
    /// The trigger whose codes are open, if any, so the scene shows them.
    pub codes: Option<Open>,
    /// The wild menu, while RB's held typing a word in the word editor.
    pub wild: Option<WildShown>,
}

pub struct PadActions {
    /// The buttons at the last report, with the left stick's directions, and without.
    buttons: Buttons,
    own_buttons: Buttons,
    right: RightStick,
    /// Each stick's flicks, which are digits while a number's entered.
    flicks: [Flick; 2],
    system: SystemButton,
    chooser: Chooser,
    wild: Option<WildHold>,
}

impl Default for PadActions {
    fn default() -> Self {
        Self::new()
    }
}

impl PadActions {
    pub const fn new() -> Self {
        Self { buttons: Buttons::NONE, own_buttons: Buttons::NONE, right: RightStick::new(), flicks: [Flick::new(), Flick::new()], system: SystemButton::new(), chooser: Chooser::new(), wild: None }
    }

    /// Takes in the controller's state at `now`, in microseconds, and returns the actions for
    /// what's newly pressed or leaned. While the system button has the controller, only what
    /// it asks for. Otherwise nothing that means anything while the left bumper is held, as
    /// that opens the editor's wheel, which reads the state itself, or while a trigger's
    /// codes are open, but for them. What's pressed meanwhile is forgotten. `offers` is the
    /// codes the scene has, and whether it's having a number entered, which takes the
    /// bumpers, the triggers, the sticks and the codes' buttons.
    pub fn report(&mut self, pad: &Pad, now: u64, offers: &Offers) -> impl Iterator<Item = Action> + use<> {
        let was_system = self.system.state().active();
        let [left_before, right_before] = self.system.triggers();
        let asked = self.system.report(pad, now);
        let [left, right] = self.system.triggers();
        let newly = [left && !left_before, right && !right_before];
        // Pulling one stands for nothing by itself.
        let pulled = newly.contains(&true).then_some(Action::Unmapped);
        let system = was_system || self.system.state().active();
        let before = self.buttons;
        self.buttons = pad.buttons_with_stick(before);
        let leaned = self.right.step(pad.right.x, pad.right.y);
        let wheel = pad.buttons.held(Button::LeftBumper);
        let entering = offers.digits == Digits::Open;
        let ready = offers.digits == Digits::Ready;
        let characters = offers.digits == Digits::Characters;
        let lettering = offers.digits == Digits::Letters || characters;
        let free = !system && !wheel && !entering && !lettering;
        // While a word's typed, the left trigger shifts the letters, and the right one's codes
        // pick from the words it could be, the user's choice.
        self.chooser.triggers([left && free, right && (free || lettering && !system && !wheel)], newly, offers);
        let choosing = self.chooser.open().is_some();
        // Codes are buttons, so the left stick's directions aren't the D-pad's here.
        let chosen = pad.buttons.pressed(self.own_buttons).find_map(|button| self.chooser.press(button, offers));
        let digit = pad.buttons.pressed(self.own_buttons).filter_map(digits::pressed);
        let [left_flick, right_flick] = &mut self.flicks;
        let flicked_left = left_flick.step(pad.left.x, pad.left.y).and_then(|way| digits::flicked(&digits::LEFT_STICK, way));
        let flicked_right = right_flick.step(pad.right.x, pad.right.y).and_then(|way| digits::flicked(&digits::RIGHT_STICK, way));
        let entered = digit.chain(flicked_right).chain(flicked_left).chain(digits::pulled(newly)).filter(move |_| entering && !system);
        // With every character on offer, RB held is the wild menu, and a tap the wild.
        let wilds = self.wild_menu(pad, now, characters && !system && !choosing);
        let menu = self.wild.is_some();
        // A word's letters: the left trigger held shifts them.
        let lettered = pad.buttons.pressed(self.own_buttons).filter(move |_| !menu).filter_map(move |button| letters::pressed(button, left));
        let typed = lettered.filter(move |_| lettering && !system && !choosing).chain(wilds.into_iter().flatten());
        self.own_buttons = pad.buttons;
        // View is never among these, as pressing it gives the system the controller.
        let pressed = self.buttons.pressed(before).filter_map(button_pressed).map(move |action| if ready && action == Action::Delete { Action::EnterNumber } else { action });
        let taken = wheel || choosing || entering || lettering;
        // While a word's typed, the right stick pages through the words it could be, RT held
        // or not, the user's choice.
        let paged = leaned.filter(move |_| !system && (!taken || lettering));
        // The Menu button has no letter, so it's free while a word's typed: the word editor
        // leaves word entry with it.
        let free_while_lettering = move |action| lettering && !wheel && !choosing && action == Action::Run;
        pressed.chain(pulled).filter(move |&action| !system && (!taken || action == Action::Unmapped || free_while_lettering(action))).chain(paged).chain(chosen).chain(entered).chain(typed).chain(asked)
    }

    /// RB pressed, held and let go, with what's pressed meanwhile, while `open`: what it
    /// types, a character for each code finished, or the wild for a tap. Before
    /// `own_buttons` takes in this report.
    fn wild_menu(&mut self, pad: &Pad, now: u64, open: bool) -> [Option<Action>; BUTTONS_AND_WILD] {
        let mut typed = [None; BUTTONS_AND_WILD];
        if !open {
            self.wild = None;
            return typed;
        }
        if pad.buttons.pressed(self.own_buttons).any(|button| button == Button::RightBumper) {
            self.wild = Some(WildHold::new(now));
        }
        let Some(hold) = &mut self.wild else { return typed };
        let characters = pad.buttons.pressed(self.own_buttons).filter_map(|button| hold.press(button));
        for (slot, character) in typed.iter_mut().zip(characters) {
            *slot = Some(Action::Char(character));
        }
        if !pad.buttons.held(Button::RightBumper) {
            typed[BUTTONS_AND_WILD - 1] = hold.release().map(Action::Char);
            self.wild = None;
        }
        typed
    }

    /// Where the system button has got to.
    pub fn system(&self) -> State {
        self.system.state()
    }

    /// How things are now, `pad` being the state last reported.
    pub fn reported(&self, pad: &Pad) -> Reported {
        Reported { pad: self.system.for_scene(pad), system: self.system(), codes: self.chooser.open(), wild: self.wild.map(|hold| hold.shown()) }
    }
}

/// A character for each button pressed at once while RB's held, and the wild.
const BUTTONS_AND_WILD: usize = crate::codes::BUTTONS.len() + 1;

/// How long a virtual controller's state counts for without being repeated. A sender that
/// stops, or whose last packet is lost, would otherwise hold its buttons forever.
pub const HOLD_LIMIT_MICROSECONDS: u64 = 1_000_000;

/// The controller that the protocol's messages drive.
pub struct VirtualPad {
    actions: PadActions,
    state: Pad,
    /// When `state` last arrived.
    heard: u64,
}

impl Default for VirtualPad {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualPad {
    pub const fn new() -> Self {
        let centred = gip::Stick { x: 0, y: 0 };
        let state = Pad { buttons: Buttons::NONE, left_trigger: 0, right_trigger: 0, left: centred, right: centred };
        Self { actions: PadActions::new(), state, heard: 0 }
    }

    fn expired(&self, now: u64) -> bool {
        now.saturating_sub(self.heard) > HOLD_LIMIT_MICROSECONDS
    }

    /// Takes in its state at `now`, in microseconds, and returns the actions for what's new.
    pub fn report(&mut self, pad: Pad, now: u64, offers: &Offers) -> impl Iterator<Item = Action> + use<> {
        if self.expired(now) {
            // What it held was let go of since: its sticks too, which a flick needs to have
            // seen, so it's told so.
            self.actions = PadActions::new();
            self.actions.report(&Pad::default(), now, offers).for_each(drop);
        }
        self.state = pad;
        self.heard = now;
        self.actions.report(&pad, now, offers)
    }

    /// Its state as the scene should see it, if it's holding or leaning anything, and so in
    /// use.
    pub fn held(&self, now: u64) -> Option<Pad> {
        (self.state != Pad::default() && !self.expired(now)).then(|| self.actions.reported(&self.state).pad)
    }

    /// Where its system button has got to.
    pub fn system(&self, now: u64) -> State {
        if self.expired(now) { State::Idle } else { self.actions.system() }
    }

    /// The trigger whose codes are open, if any.
    pub fn codes(&self, now: u64) -> Option<Open> {
        self.actions.chooser.open().filter(|_| !self.expired(now))
    }

    /// The wild menu, while it's open.
    pub fn wild(&self, now: u64) -> Option<WildShown> {
        self.actions.wild.map(|hold| hold.shown()).filter(|_| !self.expired(now))
    }
}
