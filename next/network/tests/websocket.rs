use network::websocket::{accept_key, frame_header, receive, upgrade_response, Received, BINARY, CLOSE, MAX_HEADER_BYTES, TEXT};

const LIMIT: usize = 1024;

/// A frame as a browser sends it: whole, and masked with `mask`.
fn from_browser(opcode: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut frame = vec![0x80 | opcode];
    match payload.len() {
        length @ 0..=125 => frame.push(0x80 | length as u8),
        length @ 126..=65535 => {
            frame.push(0x80 | 126);
            frame.extend((length as u16).to_be_bytes());
        }
        length => {
            frame.push(0x80 | 127);
            frame.extend((length as u64).to_be_bytes());
        }
    }
    frame.extend(mask);
    frame.extend(payload.iter().enumerate().map(|(index, byte)| byte ^ mask[index % 4]));
    frame
}

#[test]
fn the_accept_key_is_rfc_6455s_own_example() {
    assert_eq!(&accept_key("dGhlIHNhbXBsZSBub25jZQ=="), b"s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
}

#[test]
fn the_upgrade_response_switches_protocols_with_that_key() {
    let mut out = [0; 256];
    let length = upgrade_response("dGhlIHNhbXBsZSBub25jZQ==", &mut out).unwrap();
    assert_eq!(
        std::str::from_utf8(&out[..length]).unwrap(),
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n"
    );
    assert_eq!(upgrade_response("dGhlIHNhbXBsZSBub25jZQ==", &mut [0; 64]), None);
}

#[test]
fn a_frame_headers_length_takes_one_three_or_nine_bytes() {
    let header = |opcode, length| {
        let mut out = [0; MAX_HEADER_BYTES];
        let used = frame_header(opcode, length, &mut out);
        out[..used].to_vec()
    };
    assert_eq!(header(BINARY, 125), [0x82, 125]);
    assert_eq!(header(TEXT, 126), [0x81, 126, 0, 126]);
    assert_eq!(header(BINARY, 65535), [0x82, 126, 0xFF, 0xFF]);
    assert_eq!(header(BINARY, 65536), [0x82, 127, 0, 0, 0, 0, 0, 1, 0, 0]);
}

#[test]
fn a_browsers_frame_is_unmasked_in_place() {
    for payload in [&b"hi"[..], &[7; 126], &[9; 300]] {
        let mut frame = from_browser(TEXT, payload, [0x37, 0xFA, 0x21, 0x3D]);
        frame.extend(b"next");
        let Received::Frame { opcode, payload: range, consumed } = receive(&mut frame, LIMIT) else { panic!("not a frame") };
        assert_eq!((opcode, &frame[range], consumed), (TEXT, payload, frame.len() - 4));
    }
}

#[test]
fn a_frame_still_arriving_is_incomplete() {
    let whole = from_browser(CLOSE, b"bye bye", [1, 2, 3, 4]);
    for cut in 0..whole.len() {
        assert_eq!(receive(&mut whole[..cut].to_vec(), LIMIT), Received::Incomplete, "cut at {cut}");
    }
}

#[test]
fn a_frame_too_long_for_the_limit_is_refused_before_it_arrives() {
    let whole = from_browser(BINARY, &[0; 2000], [1, 2, 3, 4]);
    assert_eq!(receive(&mut whole[..12].to_vec(), LIMIT), Received::TooLong);
}

#[test]
fn what_a_browser_wouldnt_send_is_bad() {
    let mut unmasked = vec![0x81, 2, b'h', b'i'];
    assert_eq!(receive(&mut unmasked, LIMIT), Received::Bad);
    let mut piece = from_browser(TEXT, b"hi", [1, 2, 3, 4]);
    piece[0] &= 0x7F;
    assert_eq!(receive(&mut piece, LIMIT), Received::Bad);
    let mut reserved = from_browser(TEXT, b"hi", [1, 2, 3, 4]);
    reserved[0] |= 0x40;
    assert_eq!(receive(&mut reserved, LIMIT), Received::Bad);
}
