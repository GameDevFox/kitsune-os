//! `POST /command`: a command for the kernel, named in JSON, which this turns into its
//! opcode and arguments, as `protocol::Command` defines them, so the page and any other
//! client use names and never the numbers. Anything it doesn't know exactly, including a
//! field too many, is refused with the reason, so a typo can't send something else.
//!
//! ```text
//! {"op": "show-aki", "version": 0}                         0 to 3
//! {"op": "glasses", "switch": "toggle"}                    off, on or toggle
//! {"op": "ears", "switch": "on"}                          off, on or toggle
//! {"op": "pose", "pose": "pointing"}                      gesture, pointing, joined-hands or relaxed-hands
//! {"op": "slide", "switch": "off"}                        off the screen, on to it, or toggle
//! {"op": "cube", "renderer": "gpu", "switch": "toggle"}    cpu or gpu
//! {"op": "play", "sound": "clip"}                          tone or clip
//! {"op": "eyes", "eyes": "happy"}                        open, happy, sparkle, embarrassed or angry
//! {"op": "mouth", "mouth": "large-smile"}                 open, closed, smile, large-smile, grin, pout or angry
//! {"op": "clear"}  {"op": "run-checks"}  {"op": "print-device-tree"}
//! ```

use std::io::{Read, Write};
use std::sync::Mutex;

use protocol::{Command, Eyes, Message, Mouth, Pose, Renderer, Sound, Switch};
use serde_json::{Map, Value};

use crate::input::write_packet;

const PATH: &str = "/command";
/// Far more than any command takes.
const MAX_BODY_BYTES: u64 = 1024;
const STATUS_OK: u16 = 200;
const STATUS_BAD_REQUEST: u16 = 400;
const STATUS_METHOD_NOT_ALLOWED: u16 = 405;
const STATUS_TOO_LARGE: u16 = 413;

pub struct Reply {
    pub status: u16,
    pub body: String,
}

fn reply(status: u16, body: impl Into<String>) -> Reply {
    Reply { status, body: body.into() }
}

/// Handles a request if it's for `/command`.
pub fn handle<R: Read, W: Write>(method: &str, path: &str, body: R, port: &Mutex<Option<W>>) -> Option<Reply> {
    if path != PATH {
        return None;
    }
    if method != "POST" {
        return Some(reply(STATUS_METHOD_NOT_ALLOWED, "use POST"));
    }
    let mut text = String::new();
    if body.take(MAX_BODY_BYTES + 1).read_to_string(&mut text).is_err() {
        return Some(reply(STATUS_BAD_REQUEST, "the body isn't text"));
    }
    if text.len() as u64 > MAX_BODY_BYTES {
        return Some(reply(STATUS_TOO_LARGE, "too long for a command"));
    }
    let command = match parse(&text) {
        Ok(command) => command,
        Err(reason) => return Some(reply(STATUS_BAD_REQUEST, reason)),
    };
    let status = write_packet(Message::Command(command), port);
    Some(if status == STATUS_OK { reply(status, format!("sent {command:?}")) } else { reply(status, "the kernel isn't reachable") })
}

/// The command `text` names.
pub fn parse(text: &str) -> Result<Command, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| format!("not JSON: {error}"))?;
    let object = value.as_object().ok_or("a command is a JSON object")?;
    let op = object.get("op").and_then(Value::as_str).ok_or("a command needs an \"op\" naming it")?;
    let fields = Fields { object, op };
    match op {
        "show-aki" => {
            fields.only(&["version"])?;
            let version = object.get("version").and_then(Value::as_u64).filter(|version| *version < 4);
            Ok(Command::ShowAki { version: version.ok_or("show-aki needs a \"version\" from 0 to 3")? as u8 })
        }
        "glasses" => {
            fields.only(&["switch"])?;
            Ok(Command::Glasses(fields.switch()?))
        }
        "ears" => {
            fields.only(&["switch"])?;
            Ok(Command::Ears(fields.switch()?))
        }
        "slide" => {
            fields.only(&["switch"])?;
            Ok(Command::Slide(fields.switch()?))
        }
        "pose" => {
            fields.only(&["pose"])?;
            let pose = match fields.text("pose")? {
                "gesture" => Pose::Gesture,
                "pointing" => Pose::Pointing,
                "joined-hands" => Pose::JoinedHands,
                "relaxed-hands" => Pose::RelaxedHands,
                other => return Err(format!("no pose called {other:?}: gesture, pointing, joined-hands or relaxed-hands")),
            };
            Ok(Command::Pose(pose))
        }
        "cube" => {
            fields.only(&["renderer", "switch"])?;
            let renderer = match fields.text("renderer")? {
                "cpu" => Renderer::Cpu,
                "gpu" => Renderer::Gpu,
                other => return Err(format!("no renderer called {other:?}: cpu or gpu")),
            };
            Ok(Command::Cube { renderer, switch: fields.switch()? })
        }
        "play" => {
            fields.only(&["sound"])?;
            match fields.text("sound")? {
                "tone" => Ok(Command::Play(Sound::Tone)),
                "clip" => Ok(Command::Play(Sound::Clip)),
                other => Err(format!("no sound called {other:?}: tone or clip")),
            }
        }
        "eyes" => {
            fields.only(&["eyes"])?;
            let eyes = match fields.text("eyes")? {
                "open" => Eyes::Open,
                "happy" => Eyes::Happy,
                "sparkle" => Eyes::Sparkle,
                "embarrassed" => Eyes::Embarrassed,
                "angry" => Eyes::Angry,
                other => return Err(format!("no eyes called {other:?}: open, happy, sparkle, embarrassed or angry")),
            };
            Ok(Command::Eyes(eyes))
        }
        "mouth" => {
            fields.only(&["mouth"])?;
            let mouth = match fields.text("mouth")? {
                "open" => Mouth::Open,
                "closed" => Mouth::Closed,
                "smile" => Mouth::Smile,
                "large-smile" => Mouth::LargeSmile,
                "grin" => Mouth::Grin,
                "pout" => Mouth::Pout,
                "angry" => Mouth::Angry,
                other => return Err(format!("no mouth called {other:?}: open, closed, smile, large-smile, grin, pout or angry")),
            };
            Ok(Command::Mouth(mouth))
        }
        "clear" => fields.only(&[]).map(|()| Command::Clear),
        "run-checks" => fields.only(&[]).map(|()| Command::RunChecks),
        "print-device-tree" => fields.only(&[]).map(|()| Command::PrintDeviceTree),
        other => Err(format!("no command called {other:?}")),
    }
}

/// A command's fields, for checking and reading them.
struct Fields<'a> {
    object: &'a Map<String, Value>,
    op: &'a str,
}

impl Fields<'_> {
    /// Refuses any field besides `op` and these.
    fn only(&self, allowed: &[&str]) -> Result<(), String> {
        match self.object.keys().find(|key| *key != "op" && !allowed.contains(&key.as_str())) {
            Some(key) => Err(format!("{} has no field {key:?}", self.op)),
            None => Ok(()),
        }
    }

    fn text(&self, name: &str) -> Result<&str, String> {
        self.object.get(name).and_then(Value::as_str).ok_or_else(|| format!("{} needs {name:?} as text", self.op))
    }

    fn switch(&self) -> Result<Switch, String> {
        match self.text("switch")? {
            "off" => Ok(Switch::Off),
            "on" => Ok(Switch::On),
            "toggle" => Ok(Switch::Toggle),
            other => Err(format!("no switch {other:?}: off, on or toggle")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::{Received, Receiver};

    fn post(body: &str) -> (Reply, Vec<u8>) {
        let port = Mutex::new(Some(Vec::new()));
        let reply = handle("POST", PATH, body.as_bytes(), &port).unwrap();
        (reply, port.into_inner().unwrap().unwrap())
    }

    #[test]
    fn every_command_is_named() {
        let cases = [
            (r#"{"op": "show-aki", "version": 3}"#, Command::ShowAki { version: 3 }),
            (r#"{"op": "glasses", "switch": "on"}"#, Command::Glasses(Switch::On)),
            (r#"{"switch": "off", "op": "glasses"}"#, Command::Glasses(Switch::Off)),
            (r#"{"op": "ears", "switch": "toggle"}"#, Command::Ears(Switch::Toggle)),
            (r#"{"op": "slide", "switch": "off"}"#, Command::Slide(Switch::Off)),
            (r#"{"op": "slide", "switch": "toggle"}"#, Command::Slide(Switch::Toggle)),
            (r#"{"op": "pose", "pose": "gesture"}"#, Command::Pose(Pose::Gesture)),
            (r#"{"op": "pose", "pose": "pointing"}"#, Command::Pose(Pose::Pointing)),
            (r#"{"op": "pose", "pose": "joined-hands"}"#, Command::Pose(Pose::JoinedHands)),
            (r#"{"op": "pose", "pose": "relaxed-hands"}"#, Command::Pose(Pose::RelaxedHands)),
            (r#"{"op": "cube", "renderer": "gpu", "switch": "toggle"}"#, Command::Cube { renderer: Renderer::Gpu, switch: Switch::Toggle }),
            (r#"{"op": "cube", "renderer": "cpu", "switch": "off"}"#, Command::Cube { renderer: Renderer::Cpu, switch: Switch::Off }),
            (r#"{"op": "play", "sound": "tone"}"#, Command::Play(Sound::Tone)),
            (r#"{"op": "play", "sound": "clip"}"#, Command::Play(Sound::Clip)),
            (r#"{"op": "clear"}"#, Command::Clear),
            (r#"{"op": "run-checks"}"#, Command::RunChecks),
            (r#"{"op": "print-device-tree"}"#, Command::PrintDeviceTree),
            (r#"{"op": "eyes", "eyes": "open"}"#, Command::Eyes(Eyes::Open)),
            (r#"{"op": "eyes", "eyes": "happy"}"#, Command::Eyes(Eyes::Happy)),
            (r#"{"op": "eyes", "eyes": "sparkle"}"#, Command::Eyes(Eyes::Sparkle)),
            (r#"{"op": "eyes", "eyes": "embarrassed"}"#, Command::Eyes(Eyes::Embarrassed)),
            (r#"{"op": "eyes", "eyes": "angry"}"#, Command::Eyes(Eyes::Angry)),
            (r#"{"op": "mouth", "mouth": "open"}"#, Command::Mouth(Mouth::Open)),
            (r#"{"op": "mouth", "mouth": "closed"}"#, Command::Mouth(Mouth::Closed)),
            (r#"{"op": "mouth", "mouth": "smile"}"#, Command::Mouth(Mouth::Smile)),
            (r#"{"op": "mouth", "mouth": "large-smile"}"#, Command::Mouth(Mouth::LargeSmile)),
            (r#"{"op": "mouth", "mouth": "grin"}"#, Command::Mouth(Mouth::Grin)),
            (r#"{"op": "mouth", "mouth": "pout"}"#, Command::Mouth(Mouth::Pout)),
            (r#"{"op": "mouth", "mouth": "angry"}"#, Command::Mouth(Mouth::Angry)),
        ];
        for (text, command) in cases {
            assert_eq!(parse(text), Ok(command), "{text}");
        }
    }

    #[test]
    fn anything_not_exactly_a_command_is_refused_with_why() {
        let cases = [
            ("not json", "not JSON"),
            ("[1]", "JSON object"),
            (r#"{"version": 1}"#, "\"op\""),
            (r#"{"op": "dance"}"#, "no command called \"dance\""),
            (r#"{"op": "show-aki", "version": 4}"#, "0 to 3"),
            (r#"{"op": "show-aki", "version": "1"}"#, "0 to 3"),
            (r#"{"op": "glasses", "swtich": "on"}"#, "no field \"swtich\""),
            (r#"{"op": "glasses"}"#, "\"switch\""),
            (r#"{"op": "glasses", "switch": "flip"}"#, "off, on or toggle"),
            (r#"{"op": "cube", "renderer": "fpga", "switch": "on"}"#, "cpu or gpu"),
            (r#"{"op": "play", "sound": "song"}"#, "tone or clip"),
            (r#"{"op": "clear", "now": true}"#, "no field \"now\""),
            (r#"{"op": "eyes", "eyes": "wink"}"#, "open, happy, sparkle"),
            (r#"{"op": "pose", "pose": "dab"}"#, "no pose called \"dab\""),
            (r#"{"op": "mouth", "mouth": "large_smile"}"#, "no mouth called \"large_smile\""),
            (r#"{"op": "mouth", "eyes": "open"}"#, "no field \"eyes\""),
        ];
        for (text, reason) in cases {
            let error = parse(text).expect_err(text);
            assert!(error.contains(reason), "{text}: {error}");
        }
    }

    #[test]
    fn a_command_reaches_the_port_as_its_packet() {
        let (reply, written) = post(r#"{"op": "glasses", "switch": "toggle"}"#);
        assert_eq!(reply.status, STATUS_OK);
        let mut receiver = Receiver::new();
        let received: Vec<Received> = written.iter().map(|byte| receiver.push(*byte)).filter(|got| *got != Received::Absorbed).collect();
        assert_eq!(received, [Received::Message(Message::Command(Command::Glasses(Switch::Toggle)))]);
    }

    #[test]
    fn a_refused_command_writes_nothing() {
        let (reply, written) = post(r#"{"op": "dance"}"#);
        assert_eq!(reply.status, STATUS_BAD_REQUEST);
        assert!(written.is_empty());
    }

    #[test]
    fn a_long_body_or_another_method_is_refused() {
        let (reply, _) = post(&" ".repeat(MAX_BODY_BYTES as usize + 1));
        assert_eq!(reply.status, STATUS_TOO_LARGE);
        let port = Mutex::new(Some(Vec::new()));
        assert_eq!(handle("GET", PATH, &b""[..], &port).map(|reply| reply.status), Some(STATUS_METHOD_NOT_ALLOWED));
        assert!(handle("POST", "/key", &b""[..], &port).is_none());
    }
}
