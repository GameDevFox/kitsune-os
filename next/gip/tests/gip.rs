use gip::{decode, guide_acknowledgement, power_on, Button, Buttons, Packet, Pad, Stick};

/// An input packet as a Series controller sends it: 18 bytes of fields, then more up to
/// 46 bytes in all, where Share sits 26 from the end.
fn input(menu: u8, pad: u8, triggers: [u16; 2], sticks: [i16; 4]) -> Vec<u8> {
    let mut bytes = vec![0x20, 0x00, 0x07, 0x2c, menu, pad];
    for trigger in triggers {
        bytes.extend_from_slice(&trigger.to_le_bytes());
    }
    for axis in sticks {
        bytes.extend_from_slice(&axis.to_le_bytes());
    }
    bytes.resize(46, 0);
    bytes
}

fn buttons_of(bytes: &[u8]) -> Buttons {
    match decode(bytes) {
        Some(Packet::Input { buttons, .. }) => buttons,
        other => panic!("not an input packet: {other:?}"),
    }
}

fn only(button: Button) -> Buttons {
    Buttons::NONE.with(button, true)
}

#[test]
fn an_idle_pad_holds_nothing() {
    let packet = decode(&input(0, 0, [0, 0], [0; 4])).unwrap();
    assert_eq!(packet, Packet::Input { buttons: Buttons::NONE, left_trigger: 0, right_trigger: 0, left: Stick::default(), right: Stick::default() });
}

#[test]
fn each_button_is_its_own_bit() {
    let cases = [
        (0x04, 0, Button::Menu),
        (0x08, 0, Button::View),
        (0x10, 0, Button::A),
        (0x20, 0, Button::B),
        (0x40, 0, Button::X),
        (0x80, 0, Button::Y),
        (0, 0x01, Button::Up),
        (0, 0x02, Button::Down),
        (0, 0x04, Button::Left),
        (0, 0x08, Button::Right),
        (0, 0x10, Button::LeftBumper),
        (0, 0x20, Button::RightBumper),
        (0, 0x40, Button::LeftStick),
        (0, 0x80, Button::RightStick),
    ];
    for (menu, pad, button) in cases {
        assert_eq!(buttons_of(&input(menu, pad, [0, 0], [0; 4])), only(button), "{button:?}");
    }
}

#[test]
fn share_is_read_from_near_the_end() {
    let mut bytes = input(0, 0, [0, 0], [0; 4]);
    let at = bytes.len() - 26;
    bytes[at] = 1;
    assert_eq!(buttons_of(&bytes), only(Button::Share));
}

#[test]
fn a_short_classic_packet_has_no_share() {
    let mut bytes = input(0x10, 0, [0, 0], [0; 4]);
    bytes.truncate(18);
    assert_eq!(buttons_of(&bytes), only(Button::A));
}

#[test]
fn triggers_and_sticks_are_read_little_endian() {
    let packet = decode(&input(0, 0, [1023, 512], [-32768, 32767, 1234, -5])).unwrap();
    assert_eq!(
        packet,
        Packet::Input {
            buttons: Buttons::NONE,
            left_trigger: 1023,
            right_trigger: 512,
            left: Stick { x: -32768, y: 32767 },
            right: Stick { x: 1234, y: -5 },
        }
    );
}

#[test]
fn packets_too_short_for_their_command_are_refused() {
    assert_eq!(decode(&[]), None);
    assert_eq!(decode(&input(0, 0, [0, 0], [0; 4])[..17]), None);
    assert_eq!(decode(&[0x07, 0x30, 0x01, 0x02]), None);
}

#[test]
fn other_commands_are_named_but_not_read() {
    assert_eq!(decode(&[0x03, 0x20, 0x01, 0x04, 0x80, 0, 0, 0]), Some(Packet::Other { command: 0x03 }));
    // What an Xbox Series controller, 045e:0b12, sent before it had been woken.
    let announce = [
        0x02, 0x20, 0x01, 0x1c, 0x7e, 0xed, 0x83, 0x2e, 0x63, 0xef, 0x00, 0x00, 0x5e, 0x04, 0x12, 0x0b, 0x05, 0x00, 0x09, 0x00, 0x95, 0x0a, 0x00, 0x00, 0x08, 0x04,
        0x01, 0x00, 0x01, 0x00, 0x01, 0x00,
    ];
    assert_eq!(decode(&announce), Some(Packet::Announce));
}

#[test]
fn the_xbox_button_has_its_own_packet() {
    assert_eq!(decode(&[0x07, 0x30, 0x05, 0x02, 0x01, 0x5b]), Some(Packet::Guide { held: true, sequence: 5, wants_acknowledgement: true }));
    assert_eq!(decode(&[0x07, 0x20, 0x06, 0x02, 0x00, 0x5b]), Some(Packet::Guide { held: false, sequence: 6, wants_acknowledgement: false }));
}

#[test]
fn the_packets_sent_match_xpad() {
    assert_eq!(power_on(3), [0x05, 0x20, 0x03, 0x01, 0x00]);
    assert_eq!(guide_acknowledgement(9), [0x01, 0x20, 0x09, 0x09, 0x00, 0x07, 0x20, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00]);
}

#[test]
fn the_xbox_button_survives_input_packets_until_let_go() {
    let mut pad = Pad::default();
    pad.apply(&Packet::Guide { held: true, sequence: 1, wants_acknowledgement: false });
    pad.apply(&decode(&input(0x10, 0, [0, 0], [0; 4])).unwrap());
    assert_eq!(pad.buttons, only(Button::A).with(Button::Guide, true));
    pad.apply(&Packet::Guide { held: false, sequence: 2, wants_acknowledgement: false });
    assert_eq!(pad.buttons, only(Button::A));
}

#[test]
fn an_input_packet_replaces_the_buttons_before() {
    let mut pad = Pad::default();
    pad.apply(&decode(&input(0x10, 0, [0, 0], [0; 4])).unwrap());
    pad.apply(&decode(&input(0x20, 0, [7, 0], [0; 4])).unwrap());
    assert_eq!(pad.buttons, only(Button::B));
    assert_eq!(pad.left_trigger, 7);
}

#[test]
fn pressed_is_only_what_wasnt_held_before() {
    let before = only(Button::A).with(Button::Up, true);
    let now = only(Button::A).with(Button::B, true);
    assert_eq!(now.pressed(before).collect::<Vec<_>>(), [Button::B]);
    assert_eq!(now.pressed(now).count(), 0);
}

fn leaning(x: i16, y: i16) -> Pad {
    Pad { left: Stick { x, y }, ..Pad::default() }
}

#[test]
fn a_centred_stick_presses_nothing() {
    assert_eq!(leaning(0, 0).buttons_with_stick(Buttons::NONE), Buttons::NONE);
}

#[test]
fn the_left_stick_leaning_far_presses_a_direction() {
    let far = i16::MAX;
    assert_eq!(leaning(0, far).buttons_with_stick(Buttons::NONE), only(Button::Up));
    assert_eq!(leaning(0, -far).buttons_with_stick(Buttons::NONE), only(Button::Down));
    assert_eq!(leaning(-far, 0).buttons_with_stick(Buttons::NONE), only(Button::Left));
    assert_eq!(leaning(far, 0).buttons_with_stick(Buttons::NONE), only(Button::Right));
    // The most a stick reads one way is one more than the other.
    assert_eq!(leaning(i16::MIN, 0).buttons_with_stick(Buttons::NONE), only(Button::Left));
}

#[test]
fn a_direction_stays_pressed_until_the_stick_comes_most_of_the_way_back() {
    let between = i16::MAX / 3;
    assert_eq!(leaning(between, 0).buttons_with_stick(Buttons::NONE), Buttons::NONE);
    assert_eq!(leaning(between, 0).buttons_with_stick(only(Button::Right)), only(Button::Right));
    assert_eq!(leaning(i16::MAX / 5, 0).buttons_with_stick(only(Button::Right)), Buttons::NONE);
}

#[test]
fn the_d_pad_still_counts_with_the_stick_centred() {
    let pad = Pad { buttons: only(Button::Down), ..Pad::default() };
    assert_eq!(pad.buttons_with_stick(Buttons::NONE), only(Button::Down));
}
