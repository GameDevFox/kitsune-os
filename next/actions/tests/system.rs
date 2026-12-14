use actions::codes::Offers;
use actions::pad::{PadActions, VirtualPad, HOLD_LIMIT_MICROSECONDS};
use actions::system::{Panel, Trigger, TAP_MICROSECONDS};
use actions::Action;
use gip::{Button, Buttons, Pad, Stick};

const PULLED: u16 = 1023;
const QUICK: u64 = TAP_MICROSECONDS / 5;

fn holding(buttons: &[Button]) -> Pad {
    Pad { buttons: buttons.iter().fold(Buttons::NONE, |held, &button| held.with(button, true)), ..Pad::default() }
}

fn left(buttons: &[Button]) -> Pad {
    Pad { left_trigger: PULLED, ..holding(buttons) }
}

fn right(buttons: &[Button]) -> Pad {
    Pad { right_trigger: PULLED, ..holding(buttons) }
}

/// A controller driven by steps, each a little after the last.
struct Player {
    tracker: PadActions,
    now: u64,
}

impl Player {
    fn new() -> Self {
        Self { tracker: PadActions::new(), now: 0 }
    }

    fn after(&mut self, wait: u64, pad: Pad) -> Vec<Action> {
        self.now += wait;
        self.tracker.report(&pad, self.now, &Offers::NONE).collect()
    }

    fn quick(&mut self, pad: Pad) -> Vec<Action> {
        self.after(QUICK, pad)
    }

    fn panel(&self) -> Option<Panel> {
        self.tracker.system().panel(self.now)
    }
}

#[test]
fn a_tap_leaves_when_let_go_and_shows_nothing() {
    let mut player = Player::new();
    assert_eq!(player.quick(holding(&[Button::View])), []);
    assert_eq!(player.panel(), None);
    assert_eq!(player.after(TAP_MICROSECONDS - 1, Pad::default()), [Action::Leave]);
    assert_eq!(player.panel(), None);
    assert_eq!(player.quick(Pad::default()), []);
}

#[test]
fn two_taps_leave_twice() {
    let mut player = Player::new();
    let steps = [holding(&[Button::View]), Pad::default(), holding(&[Button::View]), Pad::default()];
    assert_eq!(steps.map(|pad| player.quick(pad)).concat(), [Action::Leave, Action::Leave]);
}

#[test]
fn a_hold_shows_help_and_letting_go_then_does_nothing() {
    let mut player = Player::new();
    player.quick(holding(&[Button::View]));
    // No report is needed for the help to come: a held button may send none.
    assert_eq!(player.tracker.system().panel(player.now + TAP_MICROSECONDS - 1), None);
    assert_eq!(player.tracker.system().panel(player.now + TAP_MICROSECONDS), Some(Panel::Help));
    assert_eq!(player.after(TAP_MICROSECONDS, Pad::default()), []);
    assert_eq!(player.panel(), None);
}

#[test]
fn the_right_trigger_locks_its_mode_until_it_is_let_go_whatever_view_does() {
    let (pulled, trigger) = (right, Trigger::Right);
    let mut player = Player::new();
    player.quick(holding(&[Button::View]));
    // Quicker than the help, which needn't be waited for.
    assert_eq!(player.quick(pulled(&[Button::View])), []);
    assert_eq!(player.panel(), Some(Panel::Mode(trigger)));
    // View let go quickly, which is no tap any more.
    assert_eq!(player.quick(pulled(&[])), []);
    player.after(10 * TAP_MICROSECONDS, pulled(&[]));
    assert_eq!(player.panel(), Some(Panel::Mode(trigger)));
    assert_eq!(player.quick(Pad::default()), []);
    assert_eq!(player.panel(), None);
}

#[test]
fn letting_go_of_the_trigger_first_goes_back_to_the_help_and_never_leaves() {
    let mut player = Player::new();
    player.quick(holding(&[Button::View]));
    player.quick(right(&[Button::View]));
    assert_eq!(player.quick(holding(&[Button::View])), []);
    assert_eq!(player.panel(), Some(Panel::Help));
    assert_eq!(player.quick(Pad::default()), []);
}

#[test]
fn a_trigger_already_pulled_does_not_lock() {
    let mut player = Player::new();
    player.quick(right(&[]));
    player.quick(right(&[Button::View]));
    assert_eq!(player.panel(), None);
    assert_eq!(player.quick(right(&[])), [Action::Leave]);
}

#[test]
fn a_trigger_must_be_well_pulled_and_well_let_out() {
    let mut player = Player::new();
    let pull = |amount| Pad { right_trigger: amount, ..holding(&[Button::View]) };
    player.quick(pull(0));
    player.after(TAP_MICROSECONDS, pull(400));
    assert_eq!(player.panel(), Some(Panel::Help));
    player.quick(pull(600));
    player.quick(pull(400));
    assert_eq!(player.panel(), Some(Panel::Mode(Trigger::Right)));
    player.quick(pull(100));
    assert_eq!(player.panel(), Some(Panel::Help));
}

#[test]
fn a_face_button_with_view_held_chooses_at_once_and_is_not_the_scenes() {
    for (button, action) in [(Button::A, Action::MainMenu), (Button::X, Action::Playground), (Button::Y, Action::Explain)] {
        let mut player = Player::new();
        player.quick(holding(&[Button::View]));
        // Quicker than the help, which needn't be waited for.
        let chosen = holding(&[button, Button::View]);
        assert_eq!(player.quick(chosen), [action]);
        assert_eq!(player.panel(), None);
        assert_eq!(player.tracker.reported(&chosen).pad, Pad::default());
        // View, still held, opens nothing, and leaves nothing when let go.
        player.after(2 * TAP_MICROSECONDS, chosen);
        assert_eq!(player.panel(), None);
        assert_eq!(player.quick(holding(&[button])), []);
        assert_eq!(player.quick(Pad::default()), []);
        assert_eq!(player.quick(holding(&[Button::B])), [Action::Back], "the scene's, at once");
    }
}

#[test]
fn any_other_button_with_view_held_means_it_is_no_tap() {
    let mut player = Player::new();
    player.quick(holding(&[Button::View]));
    assert_eq!(player.quick(holding(&[Button::View, Button::B])), []);
    assert_eq!(player.panel(), Some(Panel::Help), "shown at once");
    assert_eq!(player.quick(holding(&[Button::B])), []);
}

#[test]
fn other_buttons_with_view_held_do_nothing() {
    let mut player = Player::new();
    player.quick(holding(&[Button::View]));
    for pad in [holding(&[Button::View, Button::B]), holding(&[Button::View, Button::Menu])] {
        assert_eq!(player.quick(pad), []);
        assert_eq!(player.tracker.reported(&pad).pad, Pad::default());
    }
    assert_eq!(player.panel(), Some(Panel::Help), "pressing anything shows the help at once");
    assert_eq!(player.quick(Pad::default()), [], "and isn't a tap");
}

#[test]
fn the_left_trigger_is_the_settings_page_and_a_wi_fi() {
    let mut player = Player::new();
    player.quick(holding(&[Button::View]));
    assert_eq!(player.quick(left(&[Button::View])), []);
    assert_eq!(player.panel(), Some(Panel::Mode(Trigger::Left)));
    assert_eq!(player.quick(left(&[])), [], "View let go, the page stays");
    assert_eq!(player.quick(left(&[Button::B])), [], "B is nothing there");
    assert_eq!(player.quick(left(&[Button::A])), [Action::WifiSettings]);
    assert_eq!(player.panel(), None);
}

fn asked_to_restart() -> Player {
    let mut player = Player::new();
    player.quick(holding(&[Button::View]));
    player.quick(right(&[]));
    assert_eq!(player.quick(right(&[Button::Y])), []);
    assert_eq!(player.panel(), Some(Panel::Ask(Action::Restart)));
    player
}

#[test]
fn restarting_asks_first() {
    let mut player = asked_to_restart();
    assert_eq!(player.quick(right(&[])), []);
    assert_eq!(player.quick(right(&[Button::X])), [], "not an answer");
    assert_eq!(player.panel(), Some(Panel::Ask(Action::Restart)));
    assert_eq!(player.quick(right(&[Button::A])), [Action::Restart]);
    assert_eq!(player.panel(), None);
}

#[test]
fn restarting_can_be_refused_or_abandoned() {
    let mut player = asked_to_restart();
    assert_eq!(player.quick(right(&[Button::B])), []);
    assert_eq!(player.panel(), None, "no is a choice too");
    assert_eq!(player.quick(right(&[Button::A])), [Action::Confirm], "the scene's, not a late yes");

    let mut player = asked_to_restart();
    assert_eq!(player.quick(Pad::default()), []);
    assert_eq!(player.panel(), None);
    assert_eq!(player.quick(holding(&[Button::A])), [Action::Confirm], "the scene's again");
}

#[test]
fn the_scene_gets_nothing_meant_for_the_system() {
    let mut player = Player::new();
    let leaning = Stick { x: i16::MAX, y: 0 };
    assert_eq!(player.quick(holding(&[Button::View])), []);
    let busy = Pad { left: leaning, right: leaning, ..left(&[Button::View, Button::B, Button::LeftBumper]) };
    assert_eq!(player.quick(busy), []);
    assert_eq!(player.tracker.reported(&busy).pad, Pad::default());

    // The trigger let go first: what's still held was pressed for the system.
    let after = Pad { buttons: busy.buttons.with(Button::View, false), right_trigger: 0, left_trigger: 0, ..busy };
    assert_eq!(player.quick(after), []);
    assert_eq!(player.tracker.system().panel(player.now), None);
    assert_eq!(player.tracker.reported(&after).pad.buttons, Buttons::NONE);
    player.quick(Pad::default());
    let afresh = left(&[Button::LeftBumper]);
    player.quick(afresh);
    assert_eq!(player.tracker.reported(&afresh).pad, afresh);
}

#[test]
fn a_press_as_view_is_let_go_is_still_the_systems() {
    let mut player = Player::new();
    player.quick(holding(&[Button::View]));
    assert_eq!(player.quick(holding(&[Button::X])), [Action::Leave]);
}

#[test]
fn what_was_held_before_view_is_still_the_scenes() {
    let mut player = Player::new();
    player.quick(holding(&[Button::LeftBumper]));
    let both = holding(&[Button::LeftBumper, Button::View]);
    player.quick(both);
    assert_eq!(player.tracker.reported(&both).pad, holding(&[Button::LeftBumper]));
    // And View works with the wheel open, as it does everywhere.
    assert_eq!(player.quick(holding(&[Button::LeftBumper])), [Action::Leave]);
}

#[test]
fn a_virtual_controller_that_stops_sending_lets_go_without_leaving() {
    let mut pad = VirtualPad::new();
    pad.report(holding(&[Button::View]), 0, &Offers::NONE).for_each(drop);
    assert_eq!(pad.held(0), Some(Pad::default()), "in use, but nothing for the scene");
    assert_eq!(pad.system(TAP_MICROSECONDS).panel(TAP_MICROSECONDS), Some(Panel::Help));
    let late = HOLD_LIMIT_MICROSECONDS + 1;
    assert!(!pad.system(late).active());
    assert_eq!(pad.report(Pad::default(), late, &Offers::NONE).collect::<Vec<_>>(), []);
}
