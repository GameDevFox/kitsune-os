use actions::codes::{Codes, Offers};
use actions::digits::Digits;
use actions::pad::PadActions;
use actions::system::TAP_MICROSECONDS;
use actions::Action;
use gip::{Button, Buttons, Pad, Stick};

const OPEN: Offers = Offers { left: Codes::One(5), right: Codes::One(5), digits: Digits::Open, follow_on: None };
const READY: Offers = Offers { digits: Digits::Ready, ..OPEN };
const PULLED: u16 = 1023;

fn holding(buttons: &[Button]) -> Pad {
    Pad { buttons: buttons.iter().fold(Buttons::NONE, |held, &button| held.with(button, true)), ..Pad::default() }
}

/// What each of `pads` in turn gives.
fn play(offers: Offers, pads: &[Pad]) -> Vec<Vec<Action>> {
    let mut tracker = PadActions::new();
    pads.iter().map(|pad| tracker.report(pad, 0, &offers).collect()).collect()
}

/// Pinned, as fingers learn them.
#[test]
fn each_button_is_a_digit_and_a_bumper_adds_nothing() {
    use Button::{Down, Left, Right, Up, A, B, X, Y};
    for (place, button) in [A, B, X, Y, Up, Down, Left, Right].into_iter().enumerate() {
        // Every group goes down, right, left, up, as A, B, X and Y sit: the user's order.
        assert_eq!(play(OPEN, &[holding(&[button])]), [[Action::Char(b"01237465"[place])]]);
    }
    let steps = play(OPEN, &[holding(&[Button::LeftBumper]), holding(&[Button::LeftBumper, Button::Y])]);
    assert_eq!(steps[1], [Action::Char(b'3')], "a bumper held is no high half any more");
}

#[test]
fn a_held_button_is_one_digit() {
    let steps = play(OPEN, &[holding(&[Button::A]), holding(&[Button::A])]);
    assert_eq!(steps[1], []);
}

/// The user's choice, 2026-12-12: the bumpers, not the triggers.
#[test]
fn the_left_bumper_erases_and_the_right_one_finishes_once_each() {
    for (bumper, expected) in [(Button::LeftBumper, Action::Back), (Button::RightBumper, Action::Confirm)] {
        let steps = play(OPEN, &[holding(&[bumper]), holding(&[bumper])]);
        let meaning: Vec<Vec<Action>> = steps.into_iter().map(|step| step.into_iter().filter(|&action| action != Action::Unmapped).collect()).collect();
        assert_eq!(meaning, [vec![expected], vec![]]);
    }
}

/// They make room for digits, which starts decimal, and take it back.
#[test]
fn the_right_trigger_makes_room_and_the_left_takes_it_back_and_show_no_codes() {
    let mut tracker = PadActions::new();
    for (pad, expected) in [(Pad { left_trigger: PULLED, ..Pad::default() }, vec![Action::FewerDigits]), (Pad::default(), vec![]), (Pad { right_trigger: PULLED, ..Pad::default() }, vec![Action::MoreDigits])] {
        let actions: Vec<Action> = tracker.report(&pad, 0, &OPEN).filter(|&action| action != Action::Unmapped).collect();
        assert_eq!(actions, expected);
        assert_eq!(tracker.reported(&pad).codes, None);
        // Held, it's done once.
        assert_eq!(tracker.report(&pad, 0, &OPEN).filter(|&action| action != Action::Unmapped).count(), 0);
    }
    // Closed with the trigger still pulled, its codes wait for it to be pulled again.
    let pad = Pad { right_trigger: PULLED, ..Pad::default() };
    assert_eq!(tracker.report(&pad, 0, &READY).count(), 0);
    assert_eq!(tracker.reported(&pad).codes, None);
}

#[test]
fn clicking_either_stick_is_a_minus() {
    for stick in [Button::LeftStick, Button::RightStick] {
        let entered = |offers| play(offers, &[holding(&[stick])]).concat().into_iter().filter(|&action| action != Action::Unmapped).collect::<Vec<_>>();
        assert_eq!(entered(OPEN), [Action::Char(b'-')]);
        assert_eq!(entered(READY), []);
    }
}

fn leaning(x: i16, y: i16) -> Stick {
    Stick { x, y }
}

const FAR: i16 = i16::MAX;
/// Back from a lean, but not to the middle.
const NEARLY_BACK: i16 = FAR / 3;

/// Pinned, the user's choice of 2026-12-12: the right stick is 8 to b and the left one c to
/// f, each down, right, left and up, as the D-pad is 4 to 7.
#[test]
fn flicking_a_stick_enters_eight_to_f() {
    let ways = [leaning(0, -FAR), leaning(FAR, 0), leaning(-FAR, 0), leaning(0, FAR)];
    for (stick, digits) in [(0, b"89ab"), (1, b"cdef")] {
        for (way, &digit) in ways.into_iter().zip(digits) {
            let flick = if stick == 0 { Pad { right: way, ..Pad::default() } } else { Pad { left: way, ..Pad::default() } };
            assert_eq!(play(OPEN, &[Pad::default(), flick, flick]), [vec![], vec![Action::Char(digit)], vec![]]);
        }
    }
}

#[test]
fn a_flick_counts_once_until_the_stick_has_been_back_to_the_middle() {
    for side in [0, 1] {
        let at = |x, y| if side == 0 { Pad { right: leaning(x, y), ..Pad::default() } } else { Pad { left: leaning(x, y), ..Pad::default() } };
        let (left, up) = if side == 0 { (b'a', b'b') } else { (b'e', b'f') };
        let hovering = play(OPEN, &[at(0, 0), at(-FAR, 0), at(-NEARLY_BACK, 0), at(-FAR, 0), at(0, FAR)]);
        assert_eq!(hovering.concat(), [Action::Char(left)]);
        let twice = play(OPEN, &[at(0, 0), at(-FAR, 0), at(0, 0), at(-FAR, 0)]);
        assert_eq!(twice.concat(), [Action::Char(left); 2]);
        // Through a diagonal on the way, and one held since before doesn't count.
        assert_eq!(play(OPEN, &[at(0, 0), at(-FAR / 2, FAR / 2), at(-FAR, 0)]).concat(), [Action::Char(left)]);
        assert_eq!(play(OPEN, &[at(-FAR, 0)]).concat(), []);
        assert_eq!(play(OPEN, &[at(0, 0), at(0, FAR)]).concat(), [Action::Char(up)]);
    }
}

#[test]
fn flicks_enter_nothing_unless_a_number_is_open() {
    let flick = Pad { left: leaning(0, FAR), right: leaning(0, FAR), ..Pad::default() };
    let entered: Vec<_> = play(READY, &[Pad::default(), flick]).concat().into_iter().filter(|action| matches!(action, Action::Char(_))).collect();
    assert_eq!(entered, []);
}

#[test]
fn other_buttons_do_nothing() {
    assert_eq!(play(OPEN, &[holding(&[Button::Menu])]), [[]]);
}

#[test]
fn view_is_still_the_system_button() {
    let mut tracker = PadActions::new();
    assert_eq!(tracker.report(&holding(&[Button::View]), 0, &OPEN).count(), 0);
    assert_eq!(tracker.report(&holding(&[Button::View, Button::Y]), 1, &OPEN).filter(|action| matches!(action, Action::Char(_))).count(), 0);
    let mut tracker = PadActions::new();
    tracker.report(&holding(&[Button::View]), 0, &OPEN).for_each(drop);
    let tapped: Vec<Action> = tracker.report(&Pad::default(), TAP_MICROSECONDS / 2, &OPEN).collect();
    assert_eq!(tapped, [Action::Leave]);
}

#[test]
fn x_starts_a_number_only_where_there_is_one() {
    assert_eq!(play(READY, &[holding(&[Button::X])]), [[Action::EnterNumber]]);
    assert_eq!(play(Offers::NONE, &[holding(&[Button::X])]), [[Action::Delete]]);
    // The rest are as ever.
    assert_eq!(play(READY, &[holding(&[Button::A])]), [[Action::Confirm]]);
}
