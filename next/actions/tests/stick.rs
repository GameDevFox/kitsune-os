use actions::stick::{direction, Direction, RightStick};
use actions::Action;

const FULL: i16 = i16::MAX;

#[test]
fn the_right_stick_leaning_straight_is_one_action_per_lean() {
    let mut stick = RightStick::new();
    assert_eq!(stick.step(0, 0), None);
    assert_eq!(stick.step(FULL, 0), Some(Action::End));
    // Held there: nothing more, as a button held is one press.
    assert_eq!(stick.step(FULL, 0), None);
    assert_eq!(stick.step(0, 0), None);
    assert_eq!(stick.step(-FULL, 0), Some(Action::Home));
    assert_eq!(stick.step(0, FULL), Some(Action::PageUp));
    assert_eq!(stick.step(0, -FULL), Some(Action::PageDown));
}

#[test]
fn diagonals_and_small_leans_do_nothing() {
    let mut stick = RightStick::new();
    assert_eq!(direction(FULL, FULL), Some(Direction::UpRight));
    assert_eq!(stick.step(FULL, FULL), None);
    assert_eq!(stick.step(FULL / 4, 0), None);
    // Coming round from a diagonal to straight counts as a new lean.
    assert_eq!(stick.step(FULL, FULL), None);
    assert_eq!(stick.step(FULL, 0), Some(Action::End));
}
