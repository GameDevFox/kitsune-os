use super::*;

const SOURCE: MacAddress = [0xDC, 0xA6, 0x32, 0x01, 0x02, 0x03];
const PORT: u16 = 0xBEEF;

fn built(payload: &[u8]) -> Vec<u8> {
    let mut frame = [0xAA; MAX_FRAME_BYTES];
    let length = udp_broadcast(SOURCE, PORT, PORT, payload, &mut frame);
    frame[..length].to_vec()
}

#[test]
fn the_checksum_matches_a_published_example() {
    // Wikipedia's IPv4 header checksum example, with the checksum field zeroed.
    let header = [
        0x45, 0x00, 0x00, 0x73, 0x00, 0x00, 0x40, 0x00, 0x40, 0x11, 0x00, 0x00, 0xC0, 0xA8, 0x00, 0x01, 0xC0, 0xA8, 0x00, 0xC7,
    ];
    assert_eq!(internet_checksum(&header), 0xB861);
}

#[test]
fn an_odd_length_is_summed_as_if_padded_with_zero() {
    assert_eq!(internet_checksum(&[0x12, 0x34, 0x56]), internet_checksum(&[0x12, 0x34, 0x56, 0x00]));
}

#[test]
fn a_broadcast_has_every_header_field_in_place() {
    let frame = built(b"hi");
    #[rustfmt::skip]
    let expected: [u8; 44] = [
        // Ethernet: to everyone, from us, carrying IPv4.
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,  0xDC, 0xA6, 0x32, 0x01, 0x02, 0x03,  0x08, 0x00,
        // IPv4: 30 bytes long, time to live 64, UDP, checksum worked out by Python.
        0x45, 0x00, 0x00, 0x1E,  0x00, 0x00, 0x00, 0x00,  0x40, 0x11, 0x7A, 0xD0,
        0x00, 0x00, 0x00, 0x00,  0xFF, 0xFF, 0xFF, 0xFF,
        // UDP: from and to the port, 10 bytes long, no checksum.
        0xBE, 0xEF, 0xBE, 0xEF,  0x00, 0x0A, 0x00, 0x00,
        b'h', b'i',
    ];
    assert_eq!(frame[..expected.len()], expected);
}

#[test]
fn a_short_frame_is_padded_with_zeros_to_the_minimum() {
    let frame = built(b"hi");
    assert_eq!(frame.len(), MIN_FRAME_BYTES);
    assert!(frame[44..].iter().all(|&byte| byte == 0));
}

#[test]
fn a_long_payload_sets_the_lengths_and_needs_no_padding() {
    let payload = [7; 100];
    let frame = built(&payload);
    assert_eq!(frame.len(), 14 + 20 + 8 + 100);
    assert_eq!(frame[16..18], [0, 128]);
    assert_eq!(frame[38..40], [0, 108]);
    assert_eq!(frame[42..], payload);
    assert_eq!(internet_checksum(&frame[14..34]), 0, "a header holding its checksum sums to all ones");
}

#[test]
fn the_largest_payload_fills_the_largest_frame() {
    assert_eq!(built(&[1; MAX_UDP_PAYLOAD_BYTES]).len(), MAX_FRAME_BYTES);
}

#[test]
#[should_panic(expected = "fit in one frame")]
fn a_payload_too_long_for_a_frame_is_refused() {
    built(&[1; MAX_UDP_PAYLOAD_BYTES + 1]);
}

const OTHER_PORT: u16 = 0x1234;

#[test]
fn a_built_broadcast_reads_back_its_payload() {
    assert_eq!(udp_payload(&built(b"hello"), PORT), Some(&b"hello"[..]));
}

#[test]
fn padding_after_the_datagram_isnt_payload() {
    let frame = built(b"hi");
    assert_eq!(frame.len(), MIN_FRAME_BYTES, "this one is padded");
    assert_eq!(udp_payload(&frame, PORT), Some(&b"hi"[..]));
}

#[test]
fn an_empty_payload_is_still_a_datagram() {
    assert_eq!(udp_payload(&built(b""), PORT), Some(&b""[..]));
}

#[test]
fn another_port_is_ignored() {
    assert_eq!(udp_payload(&built(b"hello"), OTHER_PORT), None);
}

/// A frame from Linux, as it would send one: a header with options, a real UDP checksum,
/// and a source port that isn't the destination.
fn with_options(payload: &[u8]) -> Vec<u8> {
    let options = [1, 1, 1, 0]; // Three no-ops and an end of options.
    let total = 24 + 8 + payload.len();
    let mut ip = vec![0x46, 0, (total >> 8) as u8, total as u8, 0x12, 0x34, 0x40, 0, 64, 17, 0, 0, 192, 168, 50, 58, 255, 255, 255, 255];
    ip.extend(options);
    let checksum = internet_checksum(&ip);
    ip[10..12].copy_from_slice(&checksum.to_be_bytes());
    let mut frame = vec![0xFF; 6];
    frame.extend([0xD8, 0xBB, 0xC1, 0xCD, 0xC8, 0xFD, 0x08, 0x00]);
    frame.extend(ip);
    frame.extend([0xC0, 0x01]);
    frame.extend(PORT.to_be_bytes());
    frame.extend(((8 + payload.len()) as u16).to_be_bytes());
    frame.extend([0xAB, 0xCD]);
    frame.extend(payload);
    frame
}

#[test]
fn a_header_with_options_is_skipped_whole() {
    assert_eq!(udp_payload(&with_options(b"key"), PORT), Some(&b"key"[..]));
}

/// Changes one byte of a frame, fixing the IP checksum unless told not to.
fn altered(at: usize, value: u8, fix_checksum: bool) -> Vec<u8> {
    let mut frame = with_options(b"key");
    frame[at] = value;
    if fix_checksum {
        frame[24..26].copy_from_slice(&[0, 0]);
        let checksum = internet_checksum(&frame[14..38]);
        frame[24..26].copy_from_slice(&checksum.to_be_bytes());
    }
    frame
}

#[test]
fn what_isnt_a_whole_udp_datagram_is_refused() {
    let cases = [
        ("not IPv4", altered(12, 0x86, true)),
        ("IPv6's version", altered(14, 0x66, true)),
        ("a header shorter than the minimum", altered(14, 0x44, true)),
        ("TCP", altered(23, 6, true)),
        ("more fragments to come", altered(20, 0x20, true)),
        ("a later fragment", altered(21, 0x01, true)),
        ("a bad header checksum", altered(22, 63, false)),
        ("an IP length past the frame", altered(17, 200, true)),
        ("an IP length shorter than its own header", altered(17, 20, true)),
        ("an IP length too short for UDP", altered(17, 24 + 7, true)),
        ("an IP length that cuts the UDP header short", altered(17, 24 + 3, true)),
        ("a UDP length past the IP length", altered(43, 200, false)),
        ("a UDP length shorter than its header", altered(43, 7, false)),
    ];
    for (what, frame) in cases {
        assert_eq!(udp_payload(&frame, PORT), None, "{what}");
    }
}

#[test]
fn a_frame_too_short_for_its_headers_is_refused() {
    let frame = with_options(b"key");
    for length in [0, 13, 14, 33] {
        assert_eq!(udp_payload(&frame[..length], PORT), None, "{length} bytes");
    }
}

#[test]
fn a_header_shorter_than_the_minimum_is_refused_even_if_it_adds_up() {
    // A 16-byte header with a correct checksum, followed by what reads as a UDP header for
    // the right port, so only its length gives it away.
    let mut ip = vec![0x44, 0, 0, 16 + 8 + 3, 0, 0, 0, 0, 64, 17, 0, 0, 192, 168, 50, 58];
    let checksum = internet_checksum(&ip);
    ip[10..12].copy_from_slice(&checksum.to_be_bytes());
    ip.extend(PORT.to_be_bytes());
    ip.extend(PORT.to_be_bytes());
    ip.extend([0, 8 + 3, 0, 0]);
    ip.extend(b"key");
    let mut frame = vec![0xFF; 6];
    frame.extend([0xD8, 0xBB, 0xC1, 0xCD, 0xC8, 0xFD, 0x08, 0x00]);
    frame.extend(ip);
    assert_eq!(udp_payload(&frame, PORT), None);
}

#[test]
fn the_payload_ends_where_udp_says_even_if_ip_carries_more() {
    let mut frame = with_options(b"keyXX");
    frame[43] = 8 + 3;
    assert_eq!(udp_payload(&frame, PORT), Some(&b"key"[..]));
}

#[test]
fn the_ports_go_where_udp_puts_them() {
    let mut frame = [0; MAX_FRAME_BYTES];
    udp_broadcast(SOURCE, 68, 67, b"x", &mut frame);
    assert_eq!(frame[34..38], [0, 68, 0, 67], "from 68, to 67");
}
