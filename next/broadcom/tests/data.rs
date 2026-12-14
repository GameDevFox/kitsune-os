//! Ethernet frames in data frames, both ways, and when the firmware will take one.

use broadcom::control::{Channel, Frame};
use broadcom::data::{encode, ethernet, may_send, MOST_ETHERNET_BYTES};

#[test]
fn a_data_frame_is_a_header_a_bdc_header_and_the_frame_padded() {
    let mut out = [0xaa; 64];
    let length = encode(&mut out, 7, &[1, 2, 3, 4, 5]).unwrap();
    assert_eq!(length, 24, "12 + 4 + 5, to a whole word");
    assert_eq!(&out[..12], &[21, 0, !21u16 as u8, (!21u16 >> 8) as u8, 7, 2, 0, 12, 0, 0, 0, 0]);
    assert_eq!(&out[12..16], &[0x20, 0, 0, 0], "BDC version 2");
    assert_eq!(&out[16..24], &[1, 2, 3, 4, 5, 0, 0, 0]);
    let header = Frame::parse(&out[..12].try_into().unwrap()).unwrap().unwrap();
    assert_eq!((header.channel, header.length), (Channel::Data, 21));
    assert_eq!(ethernet(&out[..length], &header), Some(&[1, 2, 3, 4, 5][..]), "and reads back");
}

#[test]
fn too_big_doesnt_fit() {
    // Room to spare, so it's the frame's limit that refuses, not `out`.
    let mut out = [0; 4096];
    assert!(encode(&mut out, 0, &[0; MOST_ETHERNET_BYTES]).is_some());
    assert_eq!(encode(&mut out, 0, &[0; MOST_ETHERNET_BYTES + 1]), None);
    assert_eq!(encode(&mut [0; 20], 0, &[0; 8]), None, "out too short");
}

#[test]
fn received_frames_skip_the_bdc_headers_extra_words() {
    let header = Frame { length: 30, sequence: 0, channel: Channel::Data, data_offset: 14, window: 0, flow: 0 };
    let mut frame = [0; 32];
    frame[14 + 3] = 2;
    frame[14 + 4 + 8..30].copy_from_slice(&[9, 8, 7, 6]);
    assert_eq!(ethernet(&frame, &header), Some(&[9, 8, 7, 6][..]), "past 4 bytes and 2 words");
    frame[14 + 3] = 3;
    assert_eq!(ethernet(&frame, &header), None, "nothing left");
    assert_eq!(ethernet(&frame[..16], &header), None, "the BDC header cut short");
}

#[test]
fn the_window_and_flow_control_say_when_to_send() {
    assert!(may_send(5, 6, 0));
    assert!(!may_send(6, 6, 0), "the window reached");
    assert!(!may_send(7, 6, 0), "past it");
    assert!(may_send(250, 4, 0), "across the wrap");
    assert!(!may_send(5, 6, 1 << 2), "data stopped");
    assert!(may_send(5, 6, 1 << 1), "another channel stopped");
}
