//! Microsoft's Gaming Input Protocol, GIP, as wired Xbox One and Series controllers speak
//! it over USB (interface class 255, subclass 71, protocol 208): the packet that wakes one
//! up, its input packets read into a pad's state, and the acknowledgement its Xbox button
//! asks for. The layout is Linux's `xpad` driver's (`xpadone_process_packet`), which has it
//! from reading real controllers, as Microsoft doesn't publish it.
//!
//! Every packet starts with a command, options, a sequence number and the payload's
//! length, then the payload.
#![cfg_attr(not(test), no_std)]

const COMMAND_AT: usize = 0;
const OPTIONS_AT: usize = 1;
const SEQUENCE_AT: usize = 2;

const ACKNOWLEDGE: u8 = 0x01;
const ANNOUNCE: u8 = 0x02;
const POWER: u8 = 0x05;
const VIRTUAL_KEY: u8 = 0x07;
const INPUT: u8 = 0x20;
/// Options: the packet is the protocol's own, and wants an acknowledgement.
const INTERNAL: u8 = 0x20;
const WANTS_ACKNOWLEDGEMENT: u8 = 0x10;
const POWER_ON_PAYLOAD: u8 = 0x00;

/// An input packet's fields, at these byte offsets. Triggers are unsigned and sticks
/// signed, all 16-bit little-endian.
const MENU_BUTTONS_AT: usize = 4;
const PAD_BUTTONS_AT: usize = 5;
const LEFT_TRIGGER_AT: usize = 6;
const RIGHT_TRIGGER_AT: usize = 8;
const LEFT_STICK_AT: usize = 10;
const RIGHT_STICK_AT: usize = 14;
const INPUT_BYTES: usize = 18;
/// The Series controllers' Share button is this far from the end of a longer packet.
const SHARE_FROM_END: usize = 26;
/// The Xbox button's packet: whether it's held, in the low bits of this byte.
const GUIDE_AT: usize = 4;
const GUIDE_HELD: u8 = 0x03;
const GUIDE_BYTES: usize = 5;

/// The buttons, as bits of `Buttons`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Up,
    Down,
    Left,
    Right,
    LeftBumper,
    RightBumper,
    LeftStick,
    RightStick,
    Menu,
    View,
    A,
    B,
    X,
    Y,
    Guide,
    Share,
}

const ALL: [Button; 16] = [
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

/// Which buttons are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons(u16);

impl Buttons {
    pub const NONE: Buttons = Buttons(0);

    fn bit(button: Button) -> u16 {
        1 << button as u16
    }

    pub fn held(self, button: Button) -> bool {
        self.0 & Self::bit(button) != 0
    }

    pub fn with(self, button: Button, held: bool) -> Buttons {
        if held { Buttons(self.0 | Self::bit(button)) } else { Buttons(self.0 & !Self::bit(button)) }
    }

    /// The buttons held now that weren't in `previous`.
    pub fn pressed(self, previous: Buttons) -> impl Iterator<Item = Button> {
        ALL.into_iter().filter(move |&button| self.held(button) && !previous.held(button))
    }
}

/// A stick's position, from -32768 to 32767 each way, with up and right positive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stick {
    pub x: i16,
    pub y: i16,
}

/// What a packet from the controller says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packet {
    /// Everything but the Xbox button, as it is now. Triggers run from 0 to 1023.
    Input { buttons: Buttons, left_trigger: u16, right_trigger: u16, left: Stick, right: Stick },
    /// The Xbox button, which has a packet of its own. If it asks for an acknowledgement,
    /// `guide_acknowledgement(sequence)` must be sent, or it repeats this forever and
    /// reports the button no more.
    Guide { held: bool, sequence: u8, wants_acknowledgement: bool },
    /// The controller saying it's there, waiting to be woken, its light blinking until it
    /// is: `power_on` answers it. It sends this when it starts, which can be after a
    /// power-on sent too early was missed.
    Announce,
    /// Any other command, such as its status.
    Other { command: u8 },
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn stick_at(bytes: &[u8], at: usize) -> Stick {
    Stick { x: u16_at(bytes, at) as i16, y: u16_at(bytes, at + 2) as i16 }
}

/// Reads a packet, or `None` if it's too short for what its command says it is.
pub fn decode(bytes: &[u8]) -> Option<Packet> {
    let command = *bytes.get(COMMAND_AT)?;
    match command {
        INPUT => {
            if bytes.len() < INPUT_BYTES {
                return None;
            }
            let (menu, pad) = (bytes[MENU_BUTTONS_AT], bytes[PAD_BUTTONS_AT]);
            let bit = |byte: u8, number: u8| byte & (1 << number) != 0;
            let share = bytes.len() >= SHARE_FROM_END && bit(bytes[bytes.len() - SHARE_FROM_END], 0);
            let buttons = Buttons::NONE
                .with(Button::Menu, bit(menu, 2))
                .with(Button::View, bit(menu, 3))
                .with(Button::A, bit(menu, 4))
                .with(Button::B, bit(menu, 5))
                .with(Button::X, bit(menu, 6))
                .with(Button::Y, bit(menu, 7))
                .with(Button::Up, bit(pad, 0))
                .with(Button::Down, bit(pad, 1))
                .with(Button::Left, bit(pad, 2))
                .with(Button::Right, bit(pad, 3))
                .with(Button::LeftBumper, bit(pad, 4))
                .with(Button::RightBumper, bit(pad, 5))
                .with(Button::LeftStick, bit(pad, 6))
                .with(Button::RightStick, bit(pad, 7))
                .with(Button::Share, share);
            Some(Packet::Input {
                buttons,
                left_trigger: u16_at(bytes, LEFT_TRIGGER_AT),
                right_trigger: u16_at(bytes, RIGHT_TRIGGER_AT),
                left: stick_at(bytes, LEFT_STICK_AT),
                right: stick_at(bytes, RIGHT_STICK_AT),
            })
        }
        VIRTUAL_KEY => {
            if bytes.len() < GUIDE_BYTES {
                return None;
            }
            Some(Packet::Guide {
                held: bytes[GUIDE_AT] & GUIDE_HELD != 0,
                sequence: bytes[SEQUENCE_AT],
                wants_acknowledgement: bytes[OPTIONS_AT] == WANTS_ACKNOWLEDGEMENT | INTERNAL,
            })
        }
        ANNOUNCE => Some(Packet::Announce),
        _ => Some(Packet::Other { command }),
    }
}

/// The packet that wakes a controller: until it arrives, it sends nothing.
pub fn power_on(sequence: u8) -> [u8; 5] {
    [POWER, INTERNAL, sequence, 1, POWER_ON_PAYLOAD]
}

/// Acknowledges the Xbox button's packet with this sequence number, as `xpad`'s
/// `xpadone_ack_mode_report` does.
pub fn guide_acknowledgement(sequence: u8) -> [u8; 13] {
    [ACKNOWLEDGE, INTERNAL, sequence, 9, 0, VIRTUAL_KEY, INTERNAL, 2, 0, 0, 0, 0, 0]
}

/// How far a stick must lean to count as pressing a direction, and how far back it must
/// come to let go: apart, so a stick resting near the edge doesn't flicker.
const STICK_PRESS: i16 = i16::MAX / 2;
const STICK_RELEASE: i16 = i16::MAX / 4;

/// A controller's whole state, kept up to date from its packets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pad {
    pub buttons: Buttons,
    pub left_trigger: u16,
    pub right_trigger: u16,
    pub left: Stick,
    pub right: Stick,
}

impl Pad {
    /// Takes in what a packet says. The Xbox button is kept through input packets, which
    /// don't carry it.
    pub fn apply(&mut self, packet: &Packet) {
        match *packet {
            Packet::Input { buttons, left_trigger, right_trigger, left, right } => {
                let guide = self.buttons.held(Button::Guide);
                *self = Pad { buttons: buttons.with(Button::Guide, guide), left_trigger, right_trigger, left, right };
            }
            Packet::Guide { held, .. } => self.buttons = self.buttons.with(Button::Guide, held),
            Packet::Announce | Packet::Other { .. } => {}
        }
    }

    /// The buttons, with the left stick also pressing the D-pad's directions. `previous`
    /// is what this returned last time, as a direction stays pressed until the stick comes
    /// most of the way back.
    pub fn buttons_with_stick(&self, previous: Buttons) -> Buttons {
        let lean = |amount: i16, button: Button| {
            let threshold = if previous.held(button) { STICK_RELEASE } else { STICK_PRESS };
            amount >= threshold
        };
        let Stick { x, y } = self.left;
        let (x, y) = (x.saturating_neg(), y.saturating_neg());
        let mut buttons = self.buttons;
        for (held, button) in [
            (lean(self.left.y, Button::Up), Button::Up),
            (lean(y, Button::Down), Button::Down),
            (lean(x, Button::Left), Button::Left),
            (lean(self.left.x, Button::Right), Button::Right),
        ] {
            if held {
                buttons = buttons.with(button, true);
            }
        }
        buttons
    }
}
