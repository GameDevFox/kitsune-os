//! Virtual input, which the kernel takes as if a device had sent it: the first group of long
//! opcodes. Each kind enters where its device would, and the rest of the way is shared: a
//! key at the key table, a controller's state at the button table, and an action past both,
//! straight to the scene.
//!
//! The codes here are the wire's own, so reordering an enum elsewhere changes nothing.

use actions::Action;
use gip::{Button, Buttons, Pad, Stick};
use hid_report::keyboard::Key;

const KIND_KEY: u8 = 1;
const KIND_ACTION: u8 = 2;
const KIND_PAD: u8 = 3;

/// The code of a typed character, for keys and actions alike, which its byte follows.
const CHARACTER: u8 = 0;

/// The code of triggering one of the scene's things, which its own code's number follows.
const TRIGGER: u8 = 128;
/// The same for one of its commands.
const COMMAND: u8 = 129;
// 130 and 131 were a digit entered twice and one filling the number, the right stick's
// until 2026-12-12: left unused, so an old sender's are refused rather than misread.

/// The buttons, the triggers, then each stick's x and y, 16 bits each.
const PAD_FIELDS: usize = 7;
const FIELD_BYTES: usize = 2;
const PAD_BYTES: usize = PAD_FIELDS * FIELD_BYTES;

/// Keys by code, from 1. Only ever add to the end.
const KEYS: [Key; 17] = [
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

/// Actions by code, from 1. Only ever add to the end.
const ACTIONS: [Action; 27] = [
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
    Action::LookUp,
    Action::MainMenu,
    Action::Diagnostics,
    Action::Restart,
    Action::Unmapped,
    Action::EnterNumber,
    Action::Run,
    Action::Playground,
    Action::Explain,
    Action::MoreDigits,
    Action::FewerDigits,
    Action::Insert,
    Action::Edit,
    Action::ChangeCase,
    Action::WifiSettings,
];

/// Buttons by their bit, from bit 0. Only ever add to the end.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A key pressed.
    Key(Key),
    /// An action, with no device or table involved.
    Action(Action),
    /// A controller's whole state now, buttons held and all. The kernel lets go of it all if
    /// the next doesn't come soon, so a sender repeats it for as long as it's held.
    Pad(Pad),
}

/// `item`'s code in `table`, counting from 1.
fn code_of<T: PartialEq>(table: &[T], item: &T) -> Option<u8> {
    table.iter().position(|entry| entry == item).map(|index| index as u8 + 1)
}

fn from_code<T: Copy>(table: &[T], code: u8) -> Option<T> {
    table.get(usize::from(code).checked_sub(1)?).copied()
}

/// Writes `bytes` at the start of `output`, returning how many there are.
fn put(output: &mut [u8], bytes: &[u8]) -> usize {
    output[..bytes.len()].copy_from_slice(bytes);
    bytes.len()
}

impl Input {
    /// Writes the kind, then its arguments, returning their length.
    pub(crate) fn to_bytes(self, output: &mut [u8]) -> usize {
        match self {
            Self::Key(Key::Char(byte)) => put(output, &[KIND_KEY, CHARACTER, byte]),
            Self::Key(key) => put(output, &[KIND_KEY, code_of(&KEYS, &key).expect("a test checks every key has a code")]),
            Self::Action(Action::Char(byte)) => put(output, &[KIND_ACTION, CHARACTER, byte]),
            Self::Action(Action::Trigger(index)) => put(output, &[KIND_ACTION, TRIGGER, index]),
            Self::Action(Action::Command(number)) => put(output, &[KIND_ACTION, COMMAND, number]),
            Self::Action(action) => put(output, &[KIND_ACTION, code_of(&ACTIONS, &action).expect("a test checks every action has a code")]),
            Self::Pad(pad) => {
                let held = BUTTONS.iter().enumerate().filter(|(_, &button)| pad.buttons.held(button)).fold(0u16, |bits, (bit, _)| bits | 1 << bit);
                let fields = [held, pad.left_trigger, pad.right_trigger, pad.left.x as u16, pad.left.y as u16, pad.right.x as u16, pad.right.y as u16];
                output[0] = KIND_PAD;
                for (bytes, field) in output[1..=PAD_BYTES].chunks_exact_mut(FIELD_BYTES).zip(fields) {
                    bytes.copy_from_slice(&field.to_le_bytes());
                }
                1 + PAD_BYTES
            }
        }
    }

    pub(crate) fn from_bytes(kind: u8, arguments: &[u8]) -> Option<Self> {
        match (kind, arguments) {
            (KIND_KEY, &[CHARACTER, byte]) => Some(Self::Key(Key::Char(byte))),
            (KIND_KEY, &[code]) => from_code(&KEYS, code).map(Self::Key),
            (KIND_ACTION, &[CHARACTER, byte]) => Some(Self::Action(Action::Char(byte))),
            (KIND_ACTION, &[TRIGGER, index]) => Some(Self::Action(Action::Trigger(index))),
            (KIND_ACTION, &[COMMAND, number]) => Some(Self::Action(Action::Command(number))),
            (KIND_ACTION, &[code]) => from_code(&ACTIONS, code).map(Self::Action),
            (KIND_PAD, bytes) if bytes.len() == PAD_BYTES => {
                let field = |index: usize| u16::from_le_bytes([bytes[index * FIELD_BYTES], bytes[index * FIELD_BYTES + 1]]);
                let stick = |index: usize| Stick { x: field(index) as i16, y: field(index + 1) as i16 };
                let buttons = BUTTONS.iter().enumerate().fold(Buttons::NONE, |held, (bit, &button)| held.with(button, field(0) & 1 << bit != 0));
                Some(Self::Pad(Pad { buttons, left_trigger: field(1), right_trigger: field(2), left: stick(3), right: stick(5) }))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode_packet, Message, MAX_MESSAGE_BYTES, MAX_PACKET_BYTES};

    fn wire(input: Input) -> Vec<u8> {
        let mut output = [0; MAX_MESSAGE_BYTES];
        let length = Message::Input(input).to_bytes(&mut output);
        output[..length].to_vec()
    }

    fn assert_comes_back(input: Input) {
        let mut packet = [0; MAX_PACKET_BYTES];
        let length = Message::Input(input).encode(&mut packet);
        assert_eq!(decode_packet(&packet[1..length - 1]), Some(Message::Input(input)));
    }

    /// Stops compiling when a key is added, as a reminder to give it a code.
    fn key_has_code(key: Key) -> bool {
        match key {
            Key::Char(_) => true,
            Key::Enter | Key::Escape | Key::Backspace | Key::Tab | Key::Delete | Key::Up | Key::Down | Key::Left | Key::Right => KEYS.contains(&key),
            Key::PageUp | Key::PageDown | Key::Home | Key::End | Key::F5 | Key::Insert | Key::F2 | Key::F3 => KEYS.contains(&key),
        }
    }

    /// The same for actions.
    fn action_has_code(action: Action) -> bool {
        match action {
            Action::Char(_) | Action::Trigger(_) | Action::Command(_) => true,
            Action::Up | Action::Down | Action::Left | Action::Right | Action::Confirm | Action::Back | Action::Leave => ACTIONS.contains(&action),
            Action::Delete | Action::PageUp | Action::PageDown | Action::Home | Action::End | Action::LookUp | Action::Run => ACTIONS.contains(&action),
            Action::MainMenu | Action::Diagnostics | Action::Playground | Action::Explain | Action::WifiSettings | Action::Restart | Action::Unmapped | Action::EnterNumber => ACTIONS.contains(&action),
            Action::MoreDigits | Action::FewerDigits | Action::Insert | Action::Edit | Action::ChangeCase => ACTIONS.contains(&action),
        }
    }

    #[test]
    fn every_key_and_action_comes_back_out() {
        for key in KEYS.into_iter().chain([Key::Char(b'a'), Key::Char(0), Key::Char(0xFF)]) {
            assert!(key_has_code(key));
            assert_comes_back(Input::Key(key));
        }
        for action in ACTIONS.into_iter().chain([Action::Char(b'a'), Action::Char(0), Action::Trigger(0), Action::Trigger(255), Action::Command(9)]) {
            assert!(action_has_code(action));
            assert_comes_back(Input::Action(action));
        }
    }

    #[test]
    fn a_controllers_whole_state_comes_back_out() {
        assert_comes_back(Input::Pad(Pad::default()));
        for button in BUTTONS {
            assert_comes_back(Input::Pad(Pad { buttons: Buttons::NONE.with(button, true), ..Pad::default() }));
        }
        let all = BUTTONS.iter().fold(Buttons::NONE, |held, &button| held.with(button, true));
        assert_comes_back(Input::Pad(Pad { buttons: all, left_trigger: 1023, right_trigger: 1, left: Stick { x: i16::MIN, y: i16::MAX }, right: Stick { x: -1, y: 256 } }));
    }

    #[test]
    fn the_wire_has_this_exact_form() {
        // Pinned, as the codes must outlive both the enums' order and any one sender.
        assert_eq!(wire(Input::Key(Key::Char(b'a'))), [0x82, 1, 1, 0, b'a']);
        assert_eq!(wire(Input::Key(Key::Enter)), [0x82, 1, 1, 1]);
        assert_eq!(wire(Input::Key(Key::End)), [0x82, 1, 1, 13]);
        assert_eq!(wire(Input::Key(Key::F5)), [0x82, 1, 1, 14]);
        assert_eq!(wire(Input::Action(Action::Up)), [0x82, 1, 2, 1]);
        assert_eq!(wire(Input::Action(Action::LookUp)), [0x82, 1, 2, 13]);
        assert_eq!(wire(Input::Action(Action::Restart)), [0x82, 1, 2, 16]);
        assert_eq!(wire(Input::Action(Action::Unmapped)), [0x82, 1, 2, 17]);
        assert_eq!(wire(Input::Action(Action::Trigger(4))), [0x82, 1, 2, 128, 4]);
        assert_eq!(wire(Input::Action(Action::Command(9))), [0x82, 1, 2, 129, 9]);
        assert_eq!(wire(Input::Action(Action::EnterNumber)), [0x82, 1, 2, 18]);
        assert_eq!(wire(Input::Action(Action::Run)), [0x82, 1, 2, 19]);
        assert_eq!(wire(Input::Action(Action::Playground)), [0x82, 1, 2, 20]);
        assert_eq!(wire(Input::Action(Action::Explain)), [0x82, 1, 2, 21]);
        assert_eq!(wire(Input::Action(Action::FewerDigits)), [0x82, 1, 2, 23]);
        assert_eq!(wire(Input::Action(Action::WifiSettings)), [0x82, 1, 2, 27]);
        let pad = Pad { buttons: Buttons::NONE.with(Button::LeftBumper, true).with(Button::Share, true), left_trigger: 2, right_trigger: 3, left: Stick { x: 4, y: 5 }, right: Stick { x: 6, y: -2 } };
        assert_eq!(wire(Input::Pad(pad)), [0x82, 1, 3, 0x10, 0x80, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0, 0xFE, 0xFF]);
    }

    #[test]
    fn unknown_kinds_codes_and_lengths_are_dropped() {
        for (kind, arguments) in [(0, &[1][..]), (4, &[1]), (KIND_KEY, &[]), (KIND_KEY, &[0]), (KIND_KEY, &[18]), (KIND_KEY, &[1, 1]), (KIND_ACTION, &[0]), (KIND_ACTION, &[28]), (KIND_PAD, &[0; 13]), (KIND_PAD, &[0; 15])] {
            assert_eq!(Input::from_bytes(kind, arguments), None, "{kind} {arguments:?}");
        }
        // Another group with the same kind.
        assert_eq!(Message::from_bytes(&[0x82, 3, KIND_KEY, 1]), None);
        assert_eq!(Message::from_bytes(&[0x83, 1, KIND_KEY, 1]), None);
    }
}
