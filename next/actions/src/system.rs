//! The system button, View, which means the same in every scene: see "View: the system
//! button" and "Teaching it, and help where you are" in `docs/vision.md`. A tap leaves the
//! scene. Holding it shows help, and letting go then does nothing. While it's held, a face
//! button chooses at once: A goes home, to the main menu, X to the Playground, and Y has Aki
//! explain the scene. Pressing a trigger
//! while it's held locks that trigger's mode, which lasts until something's chosen or the
//! trigger is let go, whatever happens to View: the left's is the settings page, A for
//! Wi-Fi, and the right's what's more critical.
//! Scenes see none of it.

use gip::{Button, Buttons, Pad, Stick};

use crate::Action;

/// Held for less, it's a tap. From then on the help shows, and letting go does nothing.
pub const TAP_MICROSECONDS: u64 = 500_000;

/// How far a trigger, from 0 to 1023, must be pulled to count, and how far let out to stop:
/// apart, so one resting near the edge doesn't flicker.
const TRIGGER_PRESS: u16 = 512;
const TRIGGER_RELEASE: u16 = 256;

/// What answers when an option asks first.
pub const YES: Button = Button::A;
pub const NO: Button = Button::B;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Left,
    Right,
}

/// What a face button chooses while View's held, needing only the right thumb: places to go.
pub const HELD_OPTIONS: [(Button, Action); 3] = [(Button::A, Action::MainMenu), (Button::X, Action::Playground), (Button::Y, Action::Explain)];

/// What each trigger's mode offers, by button: the settings page on the left, the user's
/// direction, and what's more critical on the right.
pub const OPTIONS: [(Trigger, Button, Action); 2] = [(Trigger::Left, Button::A, Action::WifiSettings), (Trigger::Right, Button::Y, Action::Restart)];

/// The triggers that lock a mode.
fn locks(trigger: Trigger) -> bool {
    OPTIONS.iter().any(|&(of, _, _)| of == trigger)
}

fn option(trigger: Trigger, button: Button) -> Option<Action> {
    OPTIONS.iter().find(|&&(of, by, _)| (of, by) == (trigger, button)).map(|&(_, _, action)| action)
}

/// Whether an option is hard to undo, and so asks before it's done.
fn asks_first(action: Action) -> bool {
    action == Action::Restart
}

/// What to show over the scene, which waits meanwhile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Help,
    Mode(Trigger),
    /// Whether to really do this.
    Ask(Action),
}

/// Where the system button has got to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    /// View is held, since this time, or `None` if letting go no longer leaves.
    Held { tap_since: Option<u64> },
    /// The trigger's mode, and what it's asking about, if anything.
    Locked { trigger: Trigger, asking: Option<Action> },
}

impl State {
    /// Whether the controller is the system's rather than the scene's.
    pub fn active(self) -> bool {
        self != State::Idle
    }

    pub fn panel(self, now: u64) -> Option<Panel> {
        match self {
            State::Idle => None,
            State::Held { tap_since } => (!is_tap(tap_since, now)).then_some(Panel::Help),
            State::Locked { asking: Some(action), .. } => Some(Panel::Ask(action)),
            State::Locked { trigger, asking: None } => Some(Panel::Mode(trigger)),
        }
    }
}

fn is_tap(since: Option<u64>, now: u64) -> bool {
    since.is_some_and(|since| now.saturating_sub(since) < TAP_MICROSECONDS)
}

/// The triggers pulled, left then right.
pub type Triggers = [bool; 2];

pub struct SystemButton {
    state: State,
    /// As of the last report.
    buttons: Buttons,
    triggers: Triggers,
    /// Pressed while the controller was the system's, and so kept from the scene until
    /// they're let go.
    kept: Buttons,
    kept_triggers: Triggers,
}

/// Whether `trigger` is held on `pad`, by the amount that keeps one held once it's pulled, so
/// a scene can tell its codes' follow-on stage is over once it's let go.
pub fn held(pad: &Pad, trigger: Trigger) -> bool {
    let amount = match trigger {
        Trigger::Left => pad.left_trigger,
        Trigger::Right => pad.right_trigger,
    };
    amount >= TRIGGER_RELEASE
}

impl SystemButton {
    pub const fn new() -> Self {
        Self { state: State::Idle, buttons: Buttons::NONE, triggers: [false; 2], kept: Buttons::NONE, kept_triggers: [false; 2] }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Which triggers are pulled, as of the last report, left then right.
    pub fn triggers(&self) -> Triggers {
        self.triggers
    }

    /// Takes in the controller's state at `now`, in microseconds, and returns what the
    /// system button newly asks for.
    pub fn report(&mut self, pad: &Pad, now: u64) -> Option<Action> {
        let (buttons_before, triggers_before, was_active) = (self.buttons, self.triggers, self.state.active());
        let pulled = |amount: u16, before: bool| amount >= if before { TRIGGER_RELEASE } else { TRIGGER_PRESS };
        self.buttons = pad.buttons;
        self.triggers = [pulled(pad.left_trigger, triggers_before[0]), pulled(pad.right_trigger, triggers_before[1])];
        let fresh = [self.triggers[0] && !triggers_before[0], self.triggers[1] && !triggers_before[1]];

        let action = self.step(buttons_before, fresh, now);

        let active = was_active || self.state.active();
        for button in pad.buttons.pressed(buttons_before).filter(|_| active) {
            self.kept = self.kept.with(button, true);
        }
        // `pressed` gives those in the first that aren't in the second: let go, here.
        for button in self.kept.pressed(pad.buttons) {
            self.kept = self.kept.with(button, false);
        }
        for (index, kept) in self.kept_triggers.iter_mut().enumerate() {
            *kept = self.triggers[index] && (*kept || (active && fresh[index]));
        }
        action
    }

    fn step(&mut self, before: Buttons, fresh: Triggers, now: u64) -> Option<Action> {
        let view = self.buttons.held(Button::View);
        match self.state {
            State::Idle => {
                if view && !before.held(Button::View) {
                    self.state = State::Held { tap_since: Some(now) };
                }
                None
            }
            State::Held { tap_since } => {
                let locked = match fresh {
                    [true, _] => Some(Trigger::Left),
                    [_, true] => Some(Trigger::Right),
                    _ => None,
                }
                .filter(|&trigger| locks(trigger));
                if let Some(trigger) = locked {
                    self.state = State::Locked { trigger, asking: None };
                    return None;
                }
                // Anything else pressed meanwhile means it isn't a tap.
                if self.buttons.pressed(before).next().is_some() || fresh.contains(&true) {
                    self.state = State::Held { tap_since: None };
                }
                if view {
                    // Choosing closes it at once, and View let go then does nothing.
                    let chosen = self.buttons.pressed(before).find_map(|button| HELD_OPTIONS.iter().find(|&&(by, _)| by == button).map(|&(_, action)| action));
                    if chosen.is_some() {
                        self.state = State::Idle;
                    }
                    return chosen;
                }
                self.state = State::Idle;
                is_tap(tap_since, now).then_some(Action::Leave)
            }
            State::Locked { trigger, asking } => {
                if !self.triggers[trigger as usize] {
                    self.state = if view { State::Held { tap_since: None } } else { State::Idle };
                    return None;
                }
                let pressed = self.buttons.pressed(before);
                // Choosing closes the mode at once, rather than when the trigger's let go.
                match asking {
                    None => {
                        let action = { pressed }.find_map(|button| option(trigger, button))?;
                        if asks_first(action) {
                            self.state = State::Locked { trigger, asking: Some(action) };
                            return None;
                        }
                        self.state = State::Idle;
                        Some(action)
                    }
                    Some(action) => {
                        let answer = { pressed }.find(|&button| button == YES || button == NO)?;
                        self.state = State::Idle;
                        (answer == YES).then_some(action)
                    }
                }
            }
        }
    }

    /// The controller's state as the scene should see it: without anything
    /// pressed for the system, which View always is, and with the sticks at rest while it's the system's.
    pub fn for_scene(&self, pad: &Pad) -> Pad {
        let buttons = self.kept.pressed(Buttons::NONE).fold(pad.buttons, |buttons, button| buttons.with(button, false));
        let stick = |stick: Stick| if self.state.active() { Stick::default() } else { stick };
        let trigger = |index: usize, amount: u16| if self.kept_triggers[index] { 0 } else { amount };
        Pad {
            buttons,
            left_trigger: trigger(0, pad.left_trigger),
            right_trigger: trigger(1, pad.right_trigger),
            left: stick(pad.left),
            right: stick(pad.right),
        }
    }
}

impl Default for SystemButton {
    fn default() -> Self {
        Self::new()
    }
}
