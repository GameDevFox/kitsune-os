//! What's typed after `cargo input`, turned into the messages to send, in order.

use std::time::Duration;

use actions::Action;
use gip::{Button, Pad, Stick};
use editor::programs::{Kind, Name, DOCUMENT_ENDING, ENDING};
use editor::examples::EXAMPLES;
use memview::Config;
use editor::reference;
use hid_report::keyboard::Key;
use protocol::{Input, Message};
use scenes::Which;

/// Long enough for several frames to see it, and well past a press.
const DEFAULT_HOLD: Duration = Duration::from_millis(150);
const TRIGGER_PULLED: u16 = 1023;
const LEANED: i16 = i16::MAX;
/// Between a controller's states, and for one with nothing held.
const THEN: &str = "then";
const NONE: &str = "none";

const KEYS: &[(&str, Key)] = &[
    ("enter", Key::Enter),
    ("escape", Key::Escape),
    ("backspace", Key::Backspace),
    ("tab", Key::Tab),
    ("delete", Key::Delete),
    ("up", Key::Up),
    ("down", Key::Down),
    ("left", Key::Left),
    ("right", Key::Right),
    ("page-up", Key::PageUp),
    ("page-down", Key::PageDown),
    ("home", Key::Home),
    ("end", Key::End),
    ("f5", Key::F5),
    ("insert", Key::Insert),
    ("f2", Key::F2),
    ("f3", Key::F3),
];

const ACTIONS: &[(&str, Action)] = &[
    ("up", Action::Up),
    ("down", Action::Down),
    ("left", Action::Left),
    ("right", Action::Right),
    ("confirm", Action::Confirm),
    ("back", Action::Back),
    ("leave", Action::Leave),
    ("delete", Action::Delete),
    ("page-up", Action::PageUp),
    ("page-down", Action::PageDown),
    ("home", Action::Home),
    ("end", Action::End),
    ("look-up", Action::LookUp),
    ("main-menu", Action::MainMenu),
    ("diagnostics", Action::Diagnostics),
    ("playground", Action::Playground),
    ("explain", Action::Explain),
    ("wifi-settings", Action::WifiSettings),
    ("more-digits", Action::MoreDigits),
    ("fewer-digits", Action::FewerDigits),
    ("restart", Action::Restart),
    ("insert", Action::Insert),
    ("edit", Action::Edit),
    ("change-case", Action::ChangeCase),
    ("unmapped", Action::Unmapped),
    ("enter-number", Action::EnterNumber),
    ("run", Action::Run),
];

/// Those that need nothing more said.
const SCENES: &[(&str, Which)] = &[
    ("title", Which::Title),
    ("menu", Which::Menu),
    ("playground", Which::Playground),
    ("console", Which::Console),
    ("checks", Which::Checks),
    ("programs", Which::Programs),
    ("kernel", Which::Kernel),
    ("levels", Which::Levels),
    ("worlds", Which::Worlds),
    ("documents", Which::Documents),
    ("wifi", Which::Wifi),
];

const BUTTONS: &[(&str, Button)] = &[
    ("up", Button::Up),
    ("down", Button::Down),
    ("left", Button::Left),
    ("right", Button::Right),
    ("lb", Button::LeftBumper),
    ("rb", Button::RightBumper),
    ("ls", Button::LeftStick),
    ("rs", Button::RightStick),
    ("menu", Button::Menu),
    ("view", Button::View),
    ("a", Button::A),
    ("b", Button::B),
    ("x", Button::X),
    ("y", Button::Y),
    ("guide", Button::Guide),
    ("share", Button::Share),
];

const LEANS: &[(&str, Stick)] = &[
    ("up", Stick { x: 0, y: LEANED }),
    ("up-right", Stick { x: LEANED, y: LEANED }),
    ("right", Stick { x: LEANED, y: 0 }),
    ("down-right", Stick { x: LEANED, y: -LEANED }),
    ("down", Stick { x: 0, y: -LEANED }),
    ("down-left", Stick { x: -LEANED, y: -LEANED }),
    ("left", Stick { x: -LEANED, y: 0 }),
    ("up-left", Stick { x: -LEANED, y: LEANED }),
];

#[derive(Debug, PartialEq)]
pub struct Plan {
    pub messages: Vec<Message>,
    /// How long each lasts before the next.
    pub hold: Duration,
}

fn find<T: Copy>(names: &[(&str, T)], name: &str, what: &str) -> Result<T, String> {
    names.iter().find(|(known, _)| *known == name).map(|&(_, value)| value).ok_or_else(|| {
        let known: Vec<&str> = names.iter().map(|&(known, _)| known).collect();
        format!("no {what} called '{name}': there's {}", known.join(", "))
    })
}

/// `name`'s byte, if it's one ASCII character that types something.
fn character(name: &str) -> Option<u8> {
    match *name.as_bytes() {
        [byte] if byte == b' ' || byte.is_ascii_graphic() => Some(byte),
        _ => None,
    }
}

fn key(name: &str) -> Result<Message, String> {
    let key = character(name).map(Key::Char).map_or_else(|| find(KEYS, name, "key"), Ok)?;
    Ok(Message::Input(Input::Key(key)))
}

fn action(name: &str) -> Result<Message, String> {
    let action = character(name).map(Action::Char).map_or_else(|| find(ACTIONS, name, "action"), Ok)?;
    Ok(Message::Input(Input::Action(action)))
}

fn hold(mut pad: Pad, name: &str) -> Result<Pad, String> {
    match name.split_once('=') {
        Some(("left", lean)) => pad.left = find(LEANS, lean, "direction")?,
        Some(("right", lean)) => pad.right = find(LEANS, lean, "direction")?,
        Some((stick, _)) => return Err(format!("no stick called '{stick}': there's left and right")),
        None if name == NONE => {}
        None if name == "lt" => pad.left_trigger = TRIGGER_PULLED,
        None if name == "rt" => pad.right_trigger = TRIGGER_PULLED,
        None => pad.buttons = pad.buttons.with(find(BUTTONS, name, "button")?, true),
    }
    Ok(pad)
}

/// Each state between `then`s, and at the end, everything let go.
fn pads(names: &[&str]) -> Result<Vec<Message>, String> {
    let mut messages = Vec::new();
    for state in names.split(|&name| name == THEN) {
        if state.is_empty() {
            return Err(format!("nothing to hold beside '{THEN}': use '{NONE}' to let go of everything"));
        }
        let pad = state.iter().try_fold(Pad::default(), |pad, name| hold(pad, name))?;
        messages.push(Message::Input(Input::Pad(pad)));
    }
    messages.push(Message::Input(Input::Pad(Pad::default())));
    Ok(messages)
}

fn mouse(names: &[&str]) -> Result<Vec<Message>, String> {
    let &[dx, dy] = names else { return Err("mouse needs how far right and how far down".to_string()) };
    let pixels = |text: &str| text.parse().map_err(|_| format!("'{text}' isn't a number of pixels"));
    Ok(vec![Message::MouseMove { dx: pixels(dx)?, dy: pixels(dy)? }])
}

fn scene(names: &[&str]) -> Result<Vec<Message>, String> {
    let which = match *names {
        ["editor", program] => {
            let file = [program.as_bytes(), ENDING].concat();
            Which::Editor(Name::from_file(&file).ok_or_else(|| format!("'{program}' is no name for a program"))?)
        }
        ["document", document] => {
            let file = [document.as_bytes(), DOCUMENT_ENDING].concat();
            Which::Document(Kind::Document.name(&file).ok_or_else(|| format!("'{document}' is no name for a document"))?)
        }
        ["memory"] => Which::Memory(Config::program(den::MEMORY)),
        ["memory", address] => Which::Memory(Config::program(u64::from_str_radix(address.trim_start_matches("0x"), 16).map_err(|_| format!("'{address}' isn't an address in hex"))?)),
        ["example", name] => Which::Example(EXAMPLES.iter().position(|example| example.name == name).ok_or_else(|| format!("no example called '{name}'"))?),
        ["reference", mnemonic] => Which::Reference(reference::find(mnemonic).ok_or_else(|| format!("no reference page for '{mnemonic}'"))?.mnemonic),
        ["level", name] => Which::Level(levels::place(name).ok_or_else(|| format!("no level called '{name}'"))?),
        ["level"] => return Err("say which level to open".to_string()),
        ["editor"] => return Err("say which program to open in the editor".to_string()),
        ["document"] => return Err("say which document to open".to_string()),
        ["example"] => return Err("say which example to open".to_string()),
        ["reference"] => return Err("say which instruction's page to open".to_string()),
        [name] => find(SCENES, name, "scene").map_err(|error| format!("{error}, document, editor, example, level, memory, reference"))?,
        _ => return Err("scene takes one at a time".to_string()),
    };
    Ok(vec![Message::Scene(which)])
}

/// Returns `None` if the user asked for help.
pub fn parse(arguments: &[String]) -> Result<Option<Plan>, String> {
    let mut arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    if arguments.contains(&"--help") {
        return Ok(None);
    }
    let mut hold = DEFAULT_HOLD;
    if let Some(at) = arguments.iter().position(|&argument| argument == "--hold") {
        let value = arguments.get(at + 1).ok_or("--hold needs a number of milliseconds")?;
        hold = Duration::from_millis(value.parse().map_err(|_| format!("--hold needs a number of milliseconds, got '{value}'"))?);
        arguments.drain(at..at + 2);
    }
    let Some((&device, names)) = arguments.split_first() else { return Err("say what to send".to_string()) };
    if names.is_empty() {
        return Err(format!("say what to send as '{device}'"));
    }
    let messages = match device {
        "key" => names.iter().map(|name| key(name)).collect::<Result<_, _>>()?,
        "action" => names.iter().map(|name| action(name)).collect::<Result<_, _>>()?,
        "pad" => pads(names)?,
        "mouse" => mouse(names)?,
        "scene" => scene(names)?,
        _ => return Err(format!("no kind of input called '{device}': there's key, action, pad, mouse, scene")),
    };
    Ok(Some(Plan { messages, hold }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gip::Buttons;

    fn messages(line: &str) -> Vec<Message> {
        parsed(line).unwrap().unwrap().messages
    }

    fn parsed(line: &str) -> Result<Option<Plan>, String> {
        parse(&line.split_whitespace().map(str::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn keys_and_actions_go_by_name_or_character() {
        assert_eq!(messages("key a enter ?"), [Key::Char(b'a'), Key::Enter, Key::Char(b'?')].map(|key| Message::Input(Input::Key(key))));
        assert_eq!(messages("action down look-up a"), [Action::Down, Action::LookUp, Action::Char(b'a')].map(|action| Message::Input(Input::Action(action))));
    }

    #[test]
    fn a_controller_goes_through_its_states_then_lets_go() {
        let lb = Pad { buttons: Buttons::NONE.with(Button::LeftBumper, true), ..Pad::default() };
        let up = Pad { left: Stick { x: 0, y: LEANED }, ..lb };
        let both = Pad { right: Stick { x: -LEANED, y: -LEANED }, right_trigger: TRIGGER_PULLED, ..up };
        let expected = [lb, up, both, Pad::default(), Pad::default()].map(|pad| Message::Input(Input::Pad(pad)));
        assert_eq!(messages("pad lb then lb left=up then lb left=up right=down-left rt then none"), expected);
    }

    #[test]
    fn the_hold_can_go_anywhere() {
        for line in ["--hold 40 key a", "key --hold 40 a", "key a --hold 40"] {
            let plan = parsed(line).unwrap().unwrap();
            assert_eq!((plan.hold, plan.messages.len()), (Duration::from_millis(40), 1), "{line}");
        }
        assert_eq!(parsed("key a").unwrap().unwrap().hold, DEFAULT_HOLD);
    }

    #[test]
    fn the_mouse_moves_either_way() {
        assert_eq!(messages("mouse 300 -2"), [Message::MouseMove { dx: 300, dy: -2 }]);
    }

    #[test]
    fn scenes_go_by_name_with_a_program_or_an_instruction_where_one_is_needed() {
        assert_eq!(messages("scene playground"), [Message::Scene(Which::Playground)]);
        assert_eq!(messages("scene editor test"), [Message::Scene(Which::Editor(Name::from_file(b"test.prg").unwrap()))]);
        assert_eq!(messages("scene document notes"), [Message::Scene(Which::Document(Kind::Document.name(b"notes.txt").unwrap()))]);
        assert_eq!(messages("scene documents"), [Message::Scene(Which::Documents)]);
        assert_eq!(messages("scene reference add"), [Message::Scene(Which::Reference("add"))]);
        assert_eq!(messages("scene example count-up"), [Message::Scene(Which::Example(4))]);
        assert_eq!(messages("scene memory"), [Message::Scene(Which::Memory(Config::program(0x8000)))]);
        assert_eq!(messages("scene memory 0x10"), [Message::Scene(Which::Memory(Config::program(0x10)))]);
    }

    #[test]
    fn anything_else_is_refused() {
        for line in ["", "key", "key entr", "action enter", "pad lb then", "pad then lb", "pad middle=up", "pad left=north", "pad lb,a", "mouse 1", "mouse 1 x", "knob 1", "scene", "scene attic", "scene editor", "scene editor a-name-far-too-long-for-a-file", "scene reference nope", "scene example", "scene example nope", "scene memory nope", "scene menu title", "key a --hold", "key a --hold x"] {
            assert!(parsed(line).is_err(), "{line}");
        }
        assert_eq!(parsed("key --help"), Ok(None));
    }
}
