//! Going straight to a scene, whatever's showing: the second group of long opcodes. The
//! scene takes the place of the one showing, so leaving it goes to whatever was below.
//!
//! The codes here are the wire's own, so reordering `Which` changes nothing.

use editor::examples::EXAMPLES;
use memview::Config;
use editor::programs::{Kind, Name};
use editor::reference;
use scenes::Which;

const KIND_REPLACE: u8 = 1;
const START_BYTES: usize = 8;

/// Scenes that need nothing more said, by code, from 1. Only ever add to the end.
const SCENES: [Which; 11] = [Which::Title, Which::Menu, Which::Playground, Which::Console, Which::Checks, Which::Programs, Which::Kernel, Which::Levels, Which::Documents, Which::Worlds, Which::Wifi];
/// Scenes whose code a name follows, well past the rest: a program's file, and a mnemonic.
const EDITOR: u8 = 128;
const REFERENCE: u8 = 129;
/// An example, by its name.
const EXAMPLE: u8 = 130;
/// The memory viewer on the Den program's view, by the address to start at, in little-endian
/// bytes. Its other views aren't sent yet.
const MEMORY: u8 = 131;
/// A level, by its place in the list, in a byte. Not by name, as the `levels` crate uses this
/// one's faces.
const LEVEL: u8 = 132;
/// The word editor, by its document's file.
const DOCUMENT: u8 = 133;

/// Writes the kind, then its arguments, returning their length.
pub(crate) fn to_bytes(which: Which, output: &mut [u8]) -> usize {
    let plain = |which| SCENES.iter().position(|&scene| scene == which).expect("a test checks every scene has a code") as u8 + 1;
    let (code, name) = match &which {
        Which::Editor(name) => (EDITOR, name.file()),
        Which::Document(name) => (DOCUMENT, name.file()),
        Which::Reference(mnemonic) => (REFERENCE, mnemonic.as_bytes()),
        Which::Example(index) => (EXAMPLE, EXAMPLES.get(*index).map_or(&[][..], |example| example.name.as_bytes())),
        Which::Level(index) => {
            output[..3].copy_from_slice(&[KIND_REPLACE, LEVEL, *index as u8]);
            return 3;
        }
        Which::Memory(config) => {
            output[..2].copy_from_slice(&[KIND_REPLACE, MEMORY]);
            output[2..2 + START_BYTES].copy_from_slice(&config.start.to_le_bytes());
            return 2 + START_BYTES;
        }
        // Never sent: its text is the kernel's, and the explain action reaches it.
        Which::Explain(_) => return 0,
        &which => (plain(which), &[][..]),
    };
    output[..2].copy_from_slice(&[KIND_REPLACE, code]);
    output[2..2 + name.len()].copy_from_slice(name);
    2 + name.len()
}

pub(crate) fn from_bytes(kind: u8, arguments: &[u8]) -> Option<Which> {
    match (kind, arguments) {
        (KIND_REPLACE, [EDITOR, file @ ..]) => Name::from_file(file).map(Which::Editor),
        (KIND_REPLACE, [DOCUMENT, file @ ..]) => Kind::Document.name(file).map(Which::Document),
        (KIND_REPLACE, [REFERENCE, mnemonic @ ..]) => reference::find(core::str::from_utf8(mnemonic).ok()?).map(|entry| Which::Reference(entry.mnemonic)),
        (KIND_REPLACE, [MEMORY, start @ ..]) => Some(Which::Memory(Config::program(u64::from_le_bytes(start.try_into().ok()?)))),
        (KIND_REPLACE, &[LEVEL, index]) => Some(Which::Level(usize::from(index))),
        (KIND_REPLACE, [EXAMPLE, name @ ..]) => EXAMPLES.iter().position(|example| example.name.as_bytes() == name).map(Which::Example),
        (KIND_REPLACE, &[code]) => SCENES.get(usize::from(code).checked_sub(1)?).copied(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode_packet, Message, MAX_MESSAGE_BYTES, MAX_PACKET_BYTES};

    fn wire(which: Which) -> Vec<u8> {
        let mut output = [0; MAX_MESSAGE_BYTES];
        let length = Message::Scene(which).to_bytes(&mut output);
        output[..length].to_vec()
    }

    /// Stops compiling when a scene is added, as a reminder to give it a code.
    fn has_code(which: Which) -> bool {
        match which {
            Which::Title | Which::Menu | Which::Playground | Which::Console | Which::Checks | Which::Programs | Which::Kernel | Which::Levels | Which::Documents | Which::Worlds | Which::Wifi => SCENES.contains(&which),
            Which::Editor(_) | Which::Document(_) | Which::Reference(_) | Which::Example(_) | Which::Memory(_) | Which::Level(_) => true,
            // Its text is the kernel's: `cargo input action explain` reaches it.
            Which::Explain(_) => false,
        }
    }

    #[test]
    fn every_scene_comes_back_out() {
        // The longest name too.
        let editors = [&b"a.prg"[..], b"twenty-characters-at.prg"].map(|file| Which::Editor(Name::from_file(file).unwrap()));
        let documents = [&b"a.txt"[..], b"twenty-characters-at.txt"].map(|file| Which::Document(Kind::Document.name(file).unwrap()));
        for which in SCENES.into_iter().chain(editors).chain(documents).chain([Which::Reference("add"), Which::Example(0), Which::Example(9), Which::Memory(Config::program(0x8000)), Which::Memory(Config::program(0xbfff)), Which::Level(0), Which::Level(3)]) {
            assert!(has_code(which));
            let mut packet = [0; MAX_PACKET_BYTES];
            let length = Message::Scene(which).encode(&mut packet);
            assert_eq!(decode_packet(&packet[1..length - 1]), Some(Message::Scene(which)));
        }
    }

    #[test]
    fn the_wire_has_this_exact_form() {
        assert_eq!(wire(Which::Title), [0x82, 2, 1, 1]);
        assert_eq!(wire(Which::Playground), [0x82, 2, 1, 3]);
        assert_eq!(wire(Which::Programs), [0x82, 2, 1, 6]);
        assert_eq!(wire(Which::Editor(Name::from_file(b"a.prg").unwrap())), [0x82, 2, 1, 128, b'a', b'.', b'p', b'r', b'g']);
        assert_eq!(wire(Which::Reference("add")), [0x82, 2, 1, 129, b'a', b'd', b'd']);
        assert_eq!(wire(Which::Example(0)), [0x82, 2, 1, 130, b'a', b'd', b'd']);
    }

    #[test]
    fn scenes_there_are_not_are_dropped() {
        for (kind, arguments) in [(0, &[1][..]), (2, &[1]), (1, &[]), (1, &[0]), (1, &[SCENES.len() as u8 + 1]), (1, &[1, 1]), (1, &[EDITOR]), (1, b"\x80a.txt"), (1, &[REFERENCE]), (1, b"\x81nope"), (1, &[REFERENCE, 0xFF]), (1, b"\x85a.prg"), (1, &[DOCUMENT])] {
            assert_eq!(from_bytes(kind, arguments), None, "{kind} {arguments:?}");
        }
    }
}
