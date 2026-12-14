use actions::system::{Panel, TAP_MICROSECONDS};
use actions::system_key::{KeyState, Pressed};
use actions::Action;
use hid_report::keyboard::Key;

const QUICK: u64 = TAP_MICROSECONDS / 5;

#[test]
fn a_tap_leaves_and_shows_nothing() {
    let mut key = KeyState::Idle;
    assert_eq!(key.press(Key::Escape, 0), Pressed::System(None));
    assert_eq!(key.panel(QUICK), None);
    assert_eq!(key.release(Key::Escape, TAP_MICROSECONDS - 1), Some(Action::Leave));
    assert_eq!(key, KeyState::Idle);
    assert_eq!(key.tap(Key::Escape, 0), (Pressed::System(None), Some(Action::Leave)), "one with no release to tell");
}

#[test]
fn a_hold_shows_help_and_letting_go_then_does_nothing() {
    let mut key = KeyState::Idle;
    key.press(Key::Escape, 0);
    assert_eq!(key.panel(TAP_MICROSECONDS - 1), None);
    assert_eq!(key.panel(TAP_MICROSECONDS), Some(Panel::Help));
    assert_eq!(key.release(Key::Escape, TAP_MICROSECONDS), None);
    assert_eq!(key.panel(TAP_MICROSECONDS), None);
}

#[test]
fn other_keys_are_the_scenes_unless_esc_is_held() {
    let mut key = KeyState::Idle;
    assert_eq!(key.press(Key::Char(b'h'), 0), Pressed::Scene);
    assert_eq!(key.tap(Key::Enter, 0), (Pressed::Scene, None));
    key.press(Key::Escape, 0);
    assert_eq!(key.press(Key::Char(b'q'), QUICK), Pressed::System(None));
    assert_eq!(key.panel(QUICK), Some(Panel::Help), "anything else pressed shows the help at once");
    assert_eq!(key.release(Key::Char(b'q'), QUICK), None);
    assert_eq!(key.release(Key::Escape, QUICK), None, "and isn't a tap");
}

#[test]
fn a_letter_with_esc_held_chooses_at_once_and_letting_go_then_does_nothing() {
    for (letter, action) in [(b'h', Action::MainMenu), (b'H', Action::MainMenu), (b'p', Action::Playground), (b'?', Action::Explain)] {
        let mut key = KeyState::Idle;
        key.press(Key::Escape, 0);
        assert_eq!(key.press(Key::Char(letter), QUICK), Pressed::System(Some(action)));
        assert_eq!(key.panel(QUICK), None);
        assert!(!key.active());
        assert_eq!(key.press(Key::Backspace, QUICK), Pressed::Scene, "the scene's at once");
        assert_eq!(key.release(Key::Escape, QUICK), None);
    }
}

fn asked_to_restart() -> KeyState {
    let mut key = KeyState::Idle;
    key.press(Key::Escape, 0);
    assert_eq!(key.press(Key::Char(b'r'), QUICK), Pressed::System(None));
    assert_eq!(key.panel(QUICK), Some(Panel::Ask(Action::Restart)));
    key
}

#[test]
fn restarting_asks_first() {
    let mut key = asked_to_restart();
    assert_eq!(key.press(Key::Char(b'y'), QUICK), Pressed::System(None), "not an answer");
    assert_eq!(key.panel(QUICK), Some(Panel::Ask(Action::Restart)));
    assert_eq!(key.press(Key::Enter, QUICK), Pressed::System(Some(Action::Restart)));
    assert_eq!(key.panel(QUICK), None);
}

#[test]
fn restarting_can_be_refused_or_abandoned() {
    let mut key = asked_to_restart();
    assert_eq!(key.press(Key::Backspace, QUICK), Pressed::System(None));
    assert_eq!(key.panel(QUICK), None);
    assert_eq!(key.press(Key::Enter, QUICK), Pressed::Scene, "the scene's, not a late yes");

    let mut key = asked_to_restart();
    assert_eq!(key.release(Key::Escape, QUICK), None);
    assert_eq!(key.press(Key::Enter, QUICK), Pressed::Scene);
}
