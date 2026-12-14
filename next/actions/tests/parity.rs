//! Keyboard and controller parity, the user's rule: every action has a way on each device,
//! or a written reason it doesn't, and every key and button either stands for an action
//! or is written down as doing nothing. A new key, button or action fails here until it's
//! decided. The lists are kept complete by `every_*`, whose matches stop compiling when a
//! variant is added.

use actions::codes::BUTTONS as CODE_BUTTONS;
use actions::stick::{from_right_stick, DIRECTIONS};
use actions::system::{HELD_OPTIONS, OPTIONS};
use actions::system_key::KEY_OPTIONS;
use actions::{button_pressed, from_button, from_key, key_pressed, Action};
use gip::Button;
use hid_report::keyboard::Key;

fn every_action(action: Action) {
    match action {
        Action::Up | Action::Down | Action::Left | Action::Right | Action::Confirm | Action::Back | Action::Leave | Action::Delete => {}
        Action::PageUp | Action::PageDown | Action::Home | Action::End | Action::Run | Action::LookUp | Action::Char(_) => {}
        Action::MainMenu | Action::Diagnostics | Action::Playground | Action::Explain | Action::WifiSettings | Action::Restart | Action::Unmapped | Action::Trigger(_) | Action::Command(_) | Action::EnterNumber => {}
        Action::MoreDigits | Action::FewerDigits | Action::Insert | Action::Edit | Action::ChangeCase => {}
    }
}

const ACTIONS: [Action; 30] = [
    Action::Up,
    Action::Down,
    Action::Left,
    Action::Right,
    Action::Confirm,
    Action::Back,
    Action::Leave,
    Action::Delete,
    Action::PageUp,
    Action::PageDown,
    Action::Home,
    Action::End,
    Action::Run,
    Action::LookUp,
    Action::MainMenu,
    Action::Diagnostics,
    Action::Playground,
    Action::Explain,
    Action::WifiSettings,
    Action::Restart,
    Action::Unmapped,
    Action::Trigger(0),
    Action::Command(0),
    Action::EnterNumber,
    Action::MoreDigits,
    Action::FewerDigits,
    Action::Char(b'a'),
    Action::Insert,
    Action::Edit,
    Action::ChangeCase,
];

fn every_key(key: Key) {
    match key {
        Key::Char(_) | Key::Enter | Key::Escape | Key::Backspace | Key::Tab | Key::Delete => {}
        Key::Up | Key::Down | Key::Left | Key::Right | Key::PageUp | Key::PageDown | Key::Home | Key::End | Key::F5 | Key::Insert | Key::F2 | Key::F3 => {}
    }
}

const KEYS: [Key; 19] = [
    Key::Char(b'a'),
    Key::Char(b'?'),
    Key::Enter,
    Key::Escape,
    Key::Backspace,
    Key::Tab,
    Key::Delete,
    Key::Up,
    Key::Down,
    Key::Left,
    Key::Right,
    Key::PageUp,
    Key::PageDown,
    Key::Home,
    Key::End,
    Key::F5,
    Key::Insert,
    Key::F2,
    Key::F3,
];

fn every_button(button: Button) {
    match button {
        Button::Up | Button::Down | Button::Left | Button::Right | Button::LeftBumper | Button::RightBumper | Button::LeftStick | Button::RightStick => {}
        Button::Menu | Button::View | Button::A | Button::B | Button::X | Button::Y | Button::Guide | Button::Share => {}
    }
}

const BUTTONS: [Button; 16] = [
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
    Button::Guide,
    Button::Share,
];

/// Actions only one device has, and how the other reaches the same end.
const ONE_DEVICE_ONLY: &[(Action, &str)] = &[
    (Action::Char(b'a'), "typing: the controller inserts by the table, and enters numbers by `digits`; the console has no controller typing yet"),
    (Action::Trigger(0), "select mode's: the arrows, Home, End and Enter, until the keyboard's own trigger key is decided"),
    (Action::Command(0), "command mode's: typing an instruction's letters inserts it, until the keyboard's own trigger key is decided"),
    (Action::EnterNumber, "a keyboard just types the number; `tests/digits.rs` checks X starts one"),
    (Action::MoreDigits, "the triggers' while a number's entered, in `digits`; a keyboard types it in hex, until typing it in decimal is decided"),
    (Action::FewerDigits, "the same"),
    (Action::Diagnostics, "the system button's: Checks, on the Menu"),
    (Action::Insert, "the word editor's before: X there, which a controller gives as Delete"),
    (Action::Edit, "the word editor's in place: Y there, which a controller gives as LookUp"),
    (Action::ChangeCase, "RB in the word editor, which reads it itself"),
];

/// Keys and buttons that stand for no action, and why.
const UNUSED_KEYS: &[(Key, &str)] = &[(Key::Tab, "kept for rows' names and notes, in docs/vision.md")];
const UNUSED_BUTTONS: &[(Button, &str)] = &[
    (Button::LeftBumper, "opens the wheel, which reads it itself"),
    (Button::RightBumper, "inserts from the wheel, which reads it itself"),
    (Button::LeftStick, "a minus while a number's entered, in `digits`; otherwise not decided yet"),
    (Button::RightStick, "the same"),
    (Button::Guide, "the Xbox button, which wakes the controller"),
    (Button::Share, "not decided yet"),
];

fn by_keyboard(action: Action) -> bool {
    KEYS.iter().any(|&key| key_pressed(key) == action) || KEY_OPTIONS.iter().any(|&(_, option)| option == action)
}

fn by_controller(action: Action) -> bool {
    BUTTONS.iter().any(|&button| button_pressed(button) == Some(action)) || DIRECTIONS.iter().any(|&direction| from_right_stick(direction) == Some(action)) || OPTIONS.iter().any(|&(_, _, option)| option == action) || HELD_OPTIONS.iter().any(|&(_, option)| option == action) || matches!(action, Action::EnterNumber | Action::MoreDigits | Action::FewerDigits) || matches!(action, Action::Trigger(code) | Action::Command(code) if usize::from(code) < CODE_BUTTONS.len())
}

/// Actions only tools send, with where a device does the same.
const TOOLS_ONLY: [(Action, &str); 1] = [(Action::Diagnostics, "`cargo input action diagnostics`; on either device, Checks on the Menu")];

#[test]
fn every_action_has_a_way_on_both_devices_or_a_reason() {
    ACTIONS.iter().for_each(|&action| every_action(action));
    for action in ACTIONS {
        let excused = ONE_DEVICE_ONLY.iter().any(|&(only, _)| only == action);
        assert!(excused || by_keyboard(action), "{action:?} has no key");
        assert!(excused || by_controller(action), "{action:?} has no button or stick way");
        let tools_only = TOOLS_ONLY.iter().any(|&(only, _)| only == action);
        assert!(tools_only || by_keyboard(action) || by_controller(action), "{action:?} can't be done at all");
    }
}

#[test]
fn every_key_and_button_stands_for_an_action_or_a_reason() {
    KEYS.iter().for_each(|&key| every_key(key));
    BUTTONS.iter().for_each(|&button| every_button(button));
    for key in KEYS {
        let unused = UNUSED_KEYS.iter().any(|&(listed, _)| listed == key);
        assert_ne!(from_key(key).is_some(), unused, "{key:?}: mapped and listed unused, or neither");
    }
    for button in BUTTONS {
        let unused = UNUSED_BUTTONS.iter().any(|&(listed, _)| listed == button);
        assert_ne!(from_button(button).is_some(), unused, "{button:?}: mapped and listed unused, or neither");
    }
}

#[test]
fn keys_and_buttons_match_where_both_exist() {
    assert_eq!(from_key(Key::Escape), from_button(Button::View));
    assert_eq!(from_key(Key::Backspace), from_button(Button::B));
    assert_eq!(from_key(Key::Enter), from_button(Button::A));
    assert_eq!(from_key(Key::F5), from_button(Button::Menu));
    assert_eq!(from_key(Key::Delete), from_button(Button::X));
    assert_eq!(from_key(Key::Char(b'?')), from_button(Button::Y));
    assert_eq!(Action::LookUp.typed(), Some(b'?'));
}
