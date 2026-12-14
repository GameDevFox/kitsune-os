//! Frames and commands as the firmware takes and gives them, and the regulatory pieces.

use broadcom::control::{answer, clm_piece, encode, variable, Answer, Channel, Frame, CLM_PIECE_BYTES, GET_VARIABLE};

#[test]
fn a_command_frame_is_laid_out_as_plan_9_lays_it() {
    let mut out = [0xee; 64];
    let length = encode(&mut out, 7, 0x0102, GET_VARIABLE, false, b"ver\0", 6).unwrap();
    // 12 + 16 + 6 = 34, padded to 36.
    assert_eq!(length, 36);
    assert_eq!(&out[..12], &[34, 0, !34, 0xff, 7, 0, 0, 12, 0, 0, 0, 0], "lengths, sequence, control, data offset");
    assert_eq!(&out[12..28], &[6, 1, 0, 0, 6, 0, 0, 0, 0, 0, 2, 1, 0, 0, 0, 0], "command, its length, a get, its ID");
    assert_eq!(&out[28..36], b"ver\0\0\0\0\0", "the payload, then zeros");
    let length = encode(&mut out, 0, 1, 263, true, b"abcdefgh", 0).unwrap();
    assert_eq!(length, 36, "room for the payload at least");
    assert_eq!(&out[20..22], &[2, 0], "a set");
    assert_eq!(out[16..20], [8, 0, 0, 0]);
    assert_eq!(encode(&mut [0; 64], 0, 1, 1, false, b"", 40), None, "too long for out");
    assert_eq!(encode(&mut [0; 4096], 0, 1, 1, false, b"", 2048), None, "too long for a frame");
}

#[test]
fn frame_headers_are_checked() {
    let header = |length: u16, check: u16, channel: u8| {
        let mut bytes = [0; 12];
        bytes[..2].copy_from_slice(&length.to_le_bytes());
        bytes[2..4].copy_from_slice(&check.to_le_bytes());
        bytes[4] = 9;
        bytes[5] = channel;
        bytes[7] = 14;
        bytes[8] = 4;
        bytes[9] = 3;
        bytes
    };
    assert_eq!(Frame::parse(&header(0, 0xffff, 0)), None, "no frame");
    assert_eq!(Frame::parse(&header(40, !40, 0x21)), Some(Ok(Frame { length: 40, sequence: 9, channel: Channel::Event, data_offset: 14, window: 3, flow: 4 })), "only the channel's low bits");
    assert_eq!(Frame::parse(&header(40, !41, 0)), Some(Err(())), "the lengths disagree");
    assert_eq!(Frame::parse(&header(11, !11, 0)), Some(Err(())), "shorter than a header");
    assert_eq!(Frame::parse(&header(2049, !2049, 0)), Some(Err(())), "too long");
    assert_eq!(Frame::parse(&header(2048, !2048, 2)).map(|frame| frame.unwrap().channel), Some(Channel::Data));
    assert_eq!(Frame::parse(&header(12, !12, 5)).map(|frame| frame.unwrap().channel), Some(Channel::Other(5)));
}

#[test]
fn an_answer_is_found_after_the_data_offset() {
    let mut frame = [0; 40];
    let header = Frame { length: 38, sequence: 0, channel: Channel::Control, data_offset: 14, window: 0, flow: 0 };
    frame[14 + 10..14 + 12].copy_from_slice(&5u16.to_le_bytes());
    frame[14 + 12..14 + 16].copy_from_slice(&(-23i32).to_le_bytes());
    frame[30..38].copy_from_slice(b"answered");
    assert_eq!(answer(&frame, &header), Some(Answer { id: 5, status: -23, data: b"answered" }), "only up to the frame's length");
    let short = Frame { length: 29, ..header };
    assert_eq!(answer(&frame, &short), None, "too short for a command header");
}

#[test]
fn a_variable_is_its_name_then_its_value() {
    let mut out = [0; 16];
    assert_eq!(variable(&mut out, "ver", &[]), Some(4));
    assert_eq!(&out[..4], b"ver\0");
    assert_eq!(variable(&mut out, "bus:txglom", &[0, 0, 0, 0]), Some(15));
    assert_eq!(&out[..15], b"bus:txglom\0\0\0\0\0");
    assert_eq!(variable(&mut out, "a_long_name_here", &[]), None);
}

#[test]
fn regulatory_data_goes_in_pieces() {
    let blob: Vec<u8> = (0..2 * CLM_PIECE_BYTES + 3).map(|byte| byte as u8).collect();
    let mut out = [0xee; 1500];
    assert_eq!(clm_piece(&mut out, &blob, 0), Some((12 + CLM_PIECE_BYTES, false)));
    assert_eq!(&out[..12], &[0x02, 0x10, 2, 0, 0x78, 0x05, 0, 0, 0, 0, 0, 0], "first, type 2, 1400 bytes");
    assert_eq!(out[12], 0);
    assert_eq!(clm_piece(&mut out, &blob, CLM_PIECE_BYTES).map(|(_, last)| last), Some(false));
    assert_eq!(&out[..2], &[0x00, 0x10], "neither first nor last");
    assert_eq!(clm_piece(&mut out, &blob, 2 * CLM_PIECE_BYTES), Some((12 + 8, true)), "the last 3, padded to 8");
    assert_eq!(&out[..8], &[0x04, 0x10, 2, 0, 8, 0, 0, 0]);
    assert_eq!(&out[12..20], &[blob[2800], blob[2801], blob[2802], 0, 0, 0, 0, 0]);
    // A blob that fits in one is both first and last.
    assert_eq!(clm_piece(&mut out, &blob[..CLM_PIECE_BYTES], 0), Some((12 + CLM_PIECE_BYTES, true)));
    assert_eq!(&out[..2], &[0x06, 0x10]);
}
