use actions::codes::{two, Codes, Offers, Open, BUTTONS};
use actions::pad::{PadActions, VirtualPad, HOLD_LIMIT_MICROSECONDS};
use actions::system::Trigger;
use actions::Action;
use gip::{Button, Buttons, Pad, Stick};

const THINGS: usize = 5;

fn holding(buttons: &[Button]) -> Pad {
    Pad { buttons: buttons.iter().fold(Buttons::NONE, |held, &button| held.with(button, true)), ..Pad::default() }
}

/// The same with the left trigger pulled.
fn selecting(buttons: &[Button]) -> Pad {
    Pad { left_trigger: 1023, ..holding(buttons) }
}

/// What each of `pads` in turn gives, with `offers`, and what's open after it.
fn play_with(offers: Offers, pads: &[Pad]) -> Vec<(Vec<Action>, Option<Open>)> {
    let mut tracker = PadActions::new();
    pads.iter().map(|pad| (tracker.report(pad, 0, &offers).collect(), tracker.reported(pad).codes)).collect()
}

/// The same with this many things on the left trigger, and whether it's open.
fn play(things: usize, pads: &[Pad]) -> Vec<(Vec<Action>, bool)> {
    let offers = Offers { left: if things > 0 { Codes::One(things) } else { Codes::None }, ..Offers::NONE };
    play_with(offers, pads).into_iter().map(|(actions, open)| (actions, open.is_some())).collect()
}

#[test]
fn each_code_triggers_its_thing_and_closes() {
    for (index, &code) in BUTTONS.iter().enumerate() {
        let steps = play(BUTTONS.len(), &[selecting(&[]), selecting(&[code])]);
        assert_eq!(steps, [(vec![Action::Unmapped], true), (vec![Action::Trigger(index as u8)], false)], "{code:?}");
    }
}

#[test]
fn letting_go_cancels_and_the_buttons_are_the_scenes_again() {
    let steps = play(THINGS, &[selecting(&[]), Pad::default(), holding(&[Button::A])]);
    assert_eq!(steps[1..], [(vec![], false), (vec![Action::Confirm], false)]);
}

#[test]
fn once_something_is_triggered_the_held_trigger_means_nothing() {
    let steps = play(THINGS, &[selecting(&[]), selecting(&[Button::B]), selecting(&[]), selecting(&[Button::A]), Pad::default(), selecting(&[])]);
    assert_eq!(steps[2..4], [(vec![], false), (vec![Action::Confirm], false)]);
    assert_eq!(steps[5], (vec![Action::Unmapped], true), "pulled again, it opens again");
}

#[test]
fn a_code_nothing_has_does_nothing() {
    let steps = play(THINGS, &[selecting(&[]), selecting(&[Button::Right]), selecting(&[Button::Right, Button::Y])]);
    assert_eq!(steps[1..], [(vec![], true), (vec![Action::Trigger(3)], false)]);
}

#[test]
fn where_there_is_nothing_to_trigger_buttons_stay_the_scenes() {
    assert_eq!(play(0, &[selecting(&[]), selecting(&[Button::A])]), [(vec![Action::Unmapped], false), (vec![Action::Confirm], false)]);
}

#[test]
fn nothing_but_codes_works_while_it_is_open() {
    // The left stick isn't the D-pad here, though elsewhere it stands for the same.
    let leaning = Pad { left: Stick { x: 0, y: i16::MAX }, right: Stick { x: 0, y: i16::MAX }, ..selecting(&[]) };
    let steps = play(THINGS, &[selecting(&[]), leaning, selecting(&[Button::Menu]), holding(&[Button::Menu]), Pad::default(), holding(&[Button::Menu])]);
    assert_eq!(steps[1..4], [(vec![], true), (vec![], true), (vec![], false)]);
    assert_eq!(steps[5], (vec![Action::Run], false));
}

#[test]
fn the_system_button_comes_first() {
    // With it held, the left trigger doesn't open this but the settings page, whose A is
    // its own.
    let steps = play(THINGS, &[holding(&[Button::View]), selecting(&[Button::View]), selecting(&[Button::View, Button::A])]);
    assert_eq!(steps[1..], [(vec![], false), (vec![Action::WifiSettings], false)]);
    // Pressed while this is open, it closes it, and it stays closed after.
    let steps = play(THINGS, &[selecting(&[]), selecting(&[Button::View]), selecting(&[])]);
    assert_eq!(steps[1..], [(vec![], false), (vec![Action::Leave], false)]);
}

#[test]
fn the_wheel_comes_first() {
    let steps = play(THINGS, &[holding(&[Button::LeftBumper]), selecting(&[Button::LeftBumper]), selecting(&[Button::LeftBumper, Button::B])]);
    assert_eq!(steps[1..], [(vec![Action::Unmapped], false), (vec![], false)]);
}

#[test]
fn a_virtual_controller_that_stops_lets_go() {
    let mut pad = VirtualPad::new();
    pad.report(selecting(&[]), 0, &Offers { left: Codes::One(THINGS), ..Offers::NONE }).for_each(drop);
    assert!(pad.codes(HOLD_LIMIT_MICROSECONDS).is_some());
    assert!(pad.codes(HOLD_LIMIT_MICROSECONDS + 1).is_none());
}

#[test]
fn a_button_already_held_is_not_a_code() {
    let steps = play(THINGS, &[holding(&[Button::A]), selecting(&[Button::A]), selecting(&[]), selecting(&[Button::A])]);
    assert_eq!(steps[1..], [(vec![Action::Unmapped], true), (vec![], true), (vec![Action::Trigger(0)], false)]);
}

/// The right trigger pulled.
fn commanding(buttons: &[Button]) -> Pad {
    Pad { right_trigger: 1023, ..holding(buttons) }
}

/// A then A or Y, and Up then B.
const PAIRS: Offers = Offers { left: Codes::One(THINGS), right: Codes::Two([0b1001, 0, 0, 0, 0b10, 0, 0, 0]), ..Offers::NONE };

fn right(first: Option<usize>) -> Option<Open> {
    Some(Open { trigger: Trigger::Right, first })
}

#[test]
fn two_buttons_in_turn_make_a_command() {
    let steps = play_with(PAIRS, &[commanding(&[]), commanding(&[Button::Up]), commanding(&[]), commanding(&[Button::B]), commanding(&[]), commanding(&[Button::B])]);
    assert_eq!(steps[0], (vec![Action::Unmapped], right(None)));
    assert_eq!(steps[1..3], [(vec![], right(Some(4))), (vec![], right(Some(4)))]);
    assert_eq!(steps[3], (vec![Action::Command(two(4, 1))], None));
    assert_eq!(steps[5], (vec![Action::Back], None), "the scene's again, though the trigger's held");
}

#[test]
fn the_same_button_twice_is_a_code_too() {
    let steps = play_with(PAIRS, &[commanding(&[]), commanding(&[Button::A]), commanding(&[Button::A]), commanding(&[]), commanding(&[Button::A])]);
    assert_eq!(steps[2], (vec![], right(Some(0))), "held, it's still the first press");
    assert_eq!(steps[4], (vec![Action::Command(two(0, 0))], None));
}

#[test]
fn a_button_that_leads_nowhere_changes_nothing() {
    let steps = play_with(PAIRS, &[commanding(&[]), commanding(&[Button::X]), commanding(&[Button::A]), commanding(&[Button::B]), commanding(&[Button::Y])]);
    assert_eq!(steps[1..4], [(vec![], right(None)), (vec![], right(Some(0))), (vec![], right(Some(0)))]);
    assert_eq!(steps[4], (vec![Action::Command(two(0, 3))], None));
}

#[test]
fn letting_go_forgets_the_first_button() {
    let steps = play_with(PAIRS, &[commanding(&[]), commanding(&[Button::A]), Pad::default(), commanding(&[])]);
    assert_eq!(steps[2..], [(vec![], None), (vec![Action::Unmapped], right(None))]);
}

#[test]
fn the_first_trigger_pulled_keeps_the_codes() {
    let both = |buttons: &[Button]| Pad { left_trigger: 1023, ..commanding(buttons) };
    let steps = play_with(PAIRS, &[commanding(&[]), both(&[]), both(&[Button::A]), selecting(&[]), selecting(&[Button::B])]);
    assert_eq!(steps[1..3], [(vec![Action::Unmapped], right(None)), (vec![], right(Some(0)))]);
    assert_eq!(steps[3..], [(vec![], None), (vec![Action::Back], None)], "the other must be pulled again");
}

#[test]
fn a_scene_without_codes_closes_them() {
    let mut tracker = PadActions::new();
    tracker.report(&commanding(&[]), 0, &PAIRS).for_each(drop);
    assert_eq!(tracker.reported(&commanding(&[])).codes, right(None));
    let actions: Vec<Action> = tracker.report(&commanding(&[Button::B]), 0, &Offers::NONE).collect();
    assert_eq!((actions, tracker.reported(&commanding(&[])).codes), (vec![Action::Back], None));
}

#[test]
fn a_follow_on_opens_again_while_the_trigger_is_held() {
    let follow = Offers { follow_on: Some(Trigger::Left), ..PAIRS };
    let steps = play_with(follow, &[selecting(&[]), selecting(&[Button::B]), selecting(&[]), selecting(&[Button::X])]);
    assert_eq!(steps[1], (vec![Action::Trigger(1)], None), "the first code is chosen");
    assert_eq!(steps[2], (vec![], Some(Open { trigger: Trigger::Left, first: None })), "and its follow-on opens, without pulling again");
    assert_eq!(steps[3], (vec![Action::Trigger(2)], None));
}

#[test]
fn a_follow_on_needs_its_own_trigger_held() {
    let follow = Offers { follow_on: Some(Trigger::Right), ..PAIRS };
    let steps = play_with(follow, &[selecting(&[]), selecting(&[Button::B]), selecting(&[]), selecting(&[Button::A])]);
    assert_eq!(steps[2..], [(vec![], None), (vec![Action::Confirm], None)], "the left trigger's codes stay closed");
    let let_go = play_with(Offers { follow_on: Some(Trigger::Left), ..PAIRS }, &[selecting(&[]), selecting(&[Button::B]), Pad::default(), holding(&[Button::A])]);
    assert_eq!(let_go[2..], [(vec![], None), (vec![Action::Confirm], None)], "let go, there's nothing to follow");
}

#[test]
fn a_trigger_is_held_from_the_amount_that_keeps_it_pulled() {
    use actions::system::held;
    assert!(held(&selecting(&[]), Trigger::Left));
    assert!(!held(&selecting(&[]), Trigger::Right));
    assert!(held(&commanding(&[]), Trigger::Right));
    assert!(!held(&Pad { left_trigger: 255, ..Pad::default() }, Trigger::Left));
    assert!(held(&Pad { left_trigger: 256, ..Pad::default() }, Trigger::Left));
}
