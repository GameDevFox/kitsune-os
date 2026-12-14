use actions::codes::Offers;
use actions::pad::{PadActions, VirtualPad, HOLD_LIMIT_MICROSECONDS};
use actions::Action;
use gip::{Button, Buttons, Pad, Stick};

const FAR: i16 = i16::MAX;

fn holding(buttons: &[Button]) -> Pad {
    Pad { buttons: buttons.iter().fold(Buttons::NONE, |held, &button| held.with(button, true)), ..Pad::default() }
}

fn report(tracker: &mut PadActions, pad: Pad) -> Vec<Action> {
    tracker.report(&pad, 0, &Offers::NONE).collect()
}

#[test]
fn a_press_is_one_action_however_often_it_is_reported() {
    let mut tracker = PadActions::new();
    assert_eq!(report(&mut tracker, holding(&[Button::A])), [Action::Confirm]);
    assert_eq!(report(&mut tracker, holding(&[Button::A])), []);
    assert_eq!(report(&mut tracker, holding(&[Button::A, Button::X])), [Action::Delete]);
    assert_eq!(report(&mut tracker, Pad::default()), []);
    assert_eq!(report(&mut tracker, holding(&[Button::A])), [Action::Confirm]);
}

/// For "press any button". View is let go too, as that's when its tap counts.
#[test]
fn every_button_and_trigger_does_something_but_the_xbox_button() {
    let buttons = [
        Button::Up,
        Button::Down,
        Button::Left,
        Button::Right,
        Button::LeftBumper,
        Button::RightBumper,
        Button::LeftStick,
        Button::RightStick,
        Button::Menu,
        Button::View,
        Button::A,
        Button::B,
        Button::X,
        Button::Y,
        Button::Share,
    ];
    let triggers = [Pad { left_trigger: 1023, ..Pad::default() }, Pad { right_trigger: 1023, ..Pad::default() }];
    for pad in buttons.map(|button| holding(&[button])).into_iter().chain(triggers) {
        let mut tracker = PadActions::new();
        let actions = [report(&mut tracker, pad), report(&mut tracker, pad), report(&mut tracker, Pad::default())].concat();
        assert_eq!(actions.len(), 1, "{pad:?} gave {actions:?}");
    }
    assert_eq!(report(&mut PadActions::new(), holding(&[Button::Guide])), []);
}

#[test]
fn both_sticks_give_their_actions() {
    let mut tracker = PadActions::new();
    assert_eq!(report(&mut tracker, Pad { left: Stick { x: 0, y: FAR }, ..Pad::default() }), [Action::Up]);
    assert_eq!(report(&mut tracker, Pad { right: Stick { x: 0, y: FAR }, ..Pad::default() }), [Action::PageUp]);
}

#[test]
fn the_wheel_has_the_controller_to_itself_and_what_it_was_given_stays_its() {
    let mut tracker = PadActions::new();
    let leaning = Pad { left: Stick { x: FAR, y: 0 }, right: Stick { x: FAR, y: 0 }, ..holding(&[Button::LeftBumper, Button::B]) };
    // The bumper itself still counts as a press, but nothing else does.
    assert_eq!(report(&mut tracker, leaning), [Action::Unmapped]);
    // The bumper let go first: the rest were pressed for the wheel, not afresh.
    assert_eq!(report(&mut tracker, Pad { buttons: Buttons::NONE.with(Button::B, true), ..leaning }), []);
    assert_eq!(report(&mut tracker, Pad::default()), []);
    assert_eq!(report(&mut tracker, holding(&[Button::B])), [Action::Back]);
}

#[test]
fn a_virtual_hold_lasts_only_while_it_is_repeated() {
    let mut pad = VirtualPad::new();
    assert_eq!(pad.held(0), None);
    let wheel = holding(&[Button::LeftBumper]);
    pad.report(wheel, 1000, &Offers::NONE).for_each(drop);
    assert_eq!(pad.held(1000 + HOLD_LIMIT_MICROSECONDS), Some(wheel));
    assert_eq!(pad.held(1001 + HOLD_LIMIT_MICROSECONDS), None);
    pad.report(wheel, 5000, &Offers::NONE).for_each(drop);
    assert_eq!(pad.held(1001 + HOLD_LIMIT_MICROSECONDS), Some(wheel));
    // Let go: the real controller's state is the one to use.
    pad.report(Pad::default(), 6000, &Offers::NONE).for_each(drop);
    assert_eq!(pad.held(6000), None);
}

#[test]
fn a_virtual_press_after_a_lost_release_is_a_new_one() {
    let mut pad = VirtualPad::new();
    let a = holding(&[Button::A]);
    assert_eq!(pad.report(a, 0, &Offers::NONE).collect::<Vec<_>>(), [Action::Confirm]);
    assert_eq!(pad.report(a, HOLD_LIMIT_MICROSECONDS, &Offers::NONE).collect::<Vec<_>>(), []);
    assert_eq!(pad.report(a, 2 * HOLD_LIMIT_MICROSECONDS + 1, &Offers::NONE).collect::<Vec<_>>(), [Action::Confirm]);
}

/// Found on the Pi, 2026-12-12: a flick after a pause was dropped, as the fresh tracker had
/// never seen the stick rest, though a pad that's let go of everything has.
#[test]
fn a_virtual_flick_after_a_pause_is_a_digit() {
    use actions::codes::Codes;
    use actions::digits::Digits;
    let open = Offers { left: Codes::One(5), right: Codes::One(5), digits: Digits::Open, follow_on: None };
    let mut pad = VirtualPad::new();
    let flicked = Pad { right: Stick { x: 0, y: -FAR }, ..Pad::default() };
    let later = HOLD_LIMIT_MICROSECONDS + 1;
    assert_eq!(pad.report(flicked, later, &open).collect::<Vec<_>>(), [Action::Char(b'8')]);
    assert_eq!(pad.report(Pad::default(), later + 1, &open).count(), 0);
    let again = 3 * later;
    assert_eq!(pad.report(flicked, again, &open).collect::<Vec<_>>(), [Action::Char(b'8')]);
}
