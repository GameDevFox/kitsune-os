use super::*;
use crate::frame::{internet_checksum, ipv4_frame, udp, Ipv4Address, EVERYONE, IPV4_PAYLOAD_OFFSET, MAX_FRAME_BYTES, MIN_FRAME_BYTES, PROTOCOL_ICMP};

const US: Host = Host { mac: [0xDC, 0xA6, 0x32, 0x8C, 0x10, 0x67], address: [192, 168, 50, 41] };
const PC: Host = Host { mac: [0xD8, 0xBB, 0xC1, 0xCD, 0xC8, 0xFD], address: [192, 168, 50, 58] };
const SOMEONE_ELSE: Ipv4Address = [192, 168, 50, 99];
const NO_ADDRESS: Host = Host { mac: US.mac, address: UNSPECIFIED_ADDRESS };

/// What `receive` makes of `frame`, and the reply it wrote, if any.
fn received(us: Host, frame: &[u8]) -> (Received<'_>, Vec<u8>) {
    let mut reply = [0xAA; MAX_FRAME_BYTES];
    let result = receive(us, frame, &mut reply);
    let written = match result {
        Received::Answered(length) => reply[..length].to_vec(),
        _ => Vec::new(),
    };
    (result, written)
}

/// An ARP request from the PC, as Linux sends one, asking who has `target`.
fn arp_request(target: Ipv4Address) -> Vec<u8> {
    let mut frame = vec![0xFF; 6];
    frame.extend(PC.mac);
    frame.extend([0x08, 0x06]);
    frame.extend([0, 1, 0x08, 0x00, 6, 4, 0, 1]);
    frame.extend(PC.mac);
    frame.extend(PC.address);
    frame.extend([0; 6]);
    frame.extend(target);
    frame.resize(MIN_FRAME_BYTES, 0);
    frame
}

#[test]
fn an_arp_request_for_our_address_gets_our_mac_back_to_the_asker() {
    let request = arp_request(US.address);
    let (result, reply) = received(US, &request);
    assert_eq!(result, Received::Answered(MIN_FRAME_BYTES));
    #[rustfmt::skip]
    let expected: [u8; 42] = [
        // Ethernet: straight to the asker, from us, carrying ARP.
        0xD8, 0xBB, 0xC1, 0xCD, 0xC8, 0xFD,  0xDC, 0xA6, 0x32, 0x8C, 0x10, 0x67,  0x08, 0x06,
        // Ethernet and IPv4 addresses, 6 and 4 bytes long, and a reply.
        0, 1, 0x08, 0x00, 6, 4, 0, 2,
        // Ours, then the asker's.
        0xDC, 0xA6, 0x32, 0x8C, 0x10, 0x67,  192, 168, 50, 41,
        0xD8, 0xBB, 0xC1, 0xCD, 0xC8, 0xFD,  192, 168, 50, 58,
    ];
    assert_eq!(reply[..42], expected);
    assert!(reply[42..].iter().all(|&byte| byte == 0), "padded with zeros");
}

#[test]
fn an_arp_request_for_another_address_is_left_to_its_owner() {
    assert_eq!(received(US, &arp_request(SOMEONE_ELSE)).0, Received::Ignored);
}

#[test]
fn with_no_address_no_arp_request_is_answered() {
    assert_eq!(received(NO_ADDRESS, &arp_request(UNSPECIFIED_ADDRESS)).0, Received::Ignored);
}

#[test]
fn what_isnt_an_arp_request_for_ethernet_and_ipv4_is_ignored() {
    let altered = |at: usize, value: u8| {
        let mut frame = arp_request(US.address);
        frame[at] = value;
        frame
    };
    let cases = [
        ("another ethertype", altered(13, 0x07)),
        ("another kind of hardware", altered(15, 6)),
        ("another protocol", altered(16, 0x86)),
        ("another hardware address length", altered(18, 8)),
        ("another protocol address length", altered(19, 16)),
        ("a reply", altered(21, 2)),
    ];
    for (what, frame) in cases {
        assert_eq!(received(US, &frame).0, Received::Ignored, "{what}");
    }
    assert_eq!(received(US, &arp_request(US.address)[..41]).0, Received::Ignored, "cut short");
}

#[test]
fn a_frame_for_another_mac_is_ignored() {
    let mut frame = arp_request(US.address);
    frame[0..6].copy_from_slice(&PC.mac);
    assert_eq!(received(US, &frame).0, Received::Ignored);
}

/// An echo request's ICMP message, with its checksum left at 0.
fn echo_request(data: &[u8]) -> Vec<u8> {
    let mut icmp = vec![8, 0, 0, 0, 0x12, 0x34, 0x00, 0x07];
    icmp.extend(data);
    icmp
}

/// A packet from the PC to `to` carrying `message` as `protocol`, with the checksum in
/// bytes 2 and 3 filled in, as ICMP has it.
fn packet_to(to: Host, protocol: u8, mut message: Vec<u8>) -> Vec<u8> {
    let checksum = internet_checksum(&message);
    message[2..4].copy_from_slice(&checksum.to_be_bytes());
    let mut frame = [0; MAX_FRAME_BYTES];
    let length = ipv4_frame(PC, to, protocol, message.len(), &mut frame);
    frame[IPV4_PAYLOAD_OFFSET..IPV4_PAYLOAD_OFFSET + message.len()].copy_from_slice(&message);
    frame[..length].to_vec()
}

/// An echo request from the PC to `to`, as `ping` sends one.
fn ping(to: Host, data: &[u8]) -> Vec<u8> {
    packet_to(to, PROTOCOL_ICMP, echo_request(data))
}

#[test]
fn a_ping_is_echoed_back_to_its_sender_unchanged_but_for_its_type() {
    let data = b"abcdefghijklmnopqrstuvwxyz";
    let request = ping(US, data);
    let (result, reply) = received(US, &request);
    assert!(matches!(result, Received::Answered(_)));
    assert_eq!(reply[0..6], PC.mac, "to the frame's sender");
    let packet = crate::frame::ipv4(&reply).expect("a whole IPv4 packet, with a good checksum");
    assert_eq!(packet.source, US);
    assert_eq!(packet.destination, PC.address);
    assert_eq!(packet.protocol, PROTOCOL_ICMP);
    let echo = packet.payload;
    assert_eq!(echo[0..2], [0, 0], "an echo reply");
    assert_eq!(echo[4..8], [0x12, 0x34, 0x00, 0x07], "the identifier and sequence number unchanged");
    assert_eq!(&echo[8..], data);
    assert_eq!(internet_checksum(echo), 0, "the ICMP checksum is right");
}

#[test]
fn the_largest_ping_fits_in_its_reply() {
    // `ping -s 1472`, the most that fits in a 1500-byte packet.
    let data = [0x5A; 1472];
    let request = ping(US, &data);
    let (result, reply) = received(US, &request);
    assert_eq!(result, Received::Answered(MAX_FRAME_BYTES));
    assert_eq!(reply[IPV4_PAYLOAD_OFFSET + 8..], data);
}

#[test]
fn a_ping_that_isnt_a_good_request_for_us_is_ignored() {
    let altered = |at: usize, value: u8| {
        let mut icmp = echo_request(b"data");
        icmp[at] = value;
        packet_to(US, PROTOCOL_ICMP, icmp)
    };
    let mut bad_checksum = ping(US, b"data");
    bad_checksum[IPV4_PAYLOAD_OFFSET + 8] = b'D';
    let cases = [
        ("a broadcast ping", ping(EVERYONE, b"data")),
        ("an echo reply", altered(0, 0)),
        ("another code", altered(1, 1)),
        ("a bad ICMP checksum", bad_checksum),
        ("too short for an echo header", packet_to(US, PROTOCOL_ICMP, echo_request(b"")[..7].to_vec())),
        // A whole echo request, in a packet that says it's UDP.
        ("another protocol", packet_to(US, 17, echo_request(b"data"))),
    ];
    for (what, frame) in cases {
        assert_eq!(received(US, &frame).0, Received::Ignored, "{what}");
    }
}

#[test]
fn a_ping_to_us_before_we_have_an_address_is_ignored() {
    assert_eq!(received(NO_ADDRESS, &ping(US, b"data")).0, Received::Ignored);
}

const PORT: u16 = 0x4B4A;
const PC_PORT: u16 = 40_000;

fn datagram_to(to: Host) -> Vec<u8> {
    let mut frame = [0; MAX_FRAME_BYTES];
    let length = udp(PC, to, PC_PORT, PORT, b"hello", &mut frame);
    frame[..length].to_vec()
}

#[test]
fn a_datagram_comes_with_its_sender() {
    let frame = datagram_to(US);
    let datagram = Datagram { source_port: PC_PORT, destination_port: PORT, payload: b"hello" };
    assert_eq!(received(US, &frame).0, Received::Udp { from: PC, datagram });
}

#[test]
fn with_an_address_only_datagrams_to_it_or_everyone_are_taken() {
    assert!(matches!(received(US, &datagram_to(Host { mac: US.mac, address: SOMEONE_ELSE })).0, Received::Ignored));
    assert!(matches!(received(US, &datagram_to(EVERYONE)).0, Received::Udp { .. }));
}

#[test]
fn with_no_address_a_datagram_to_any_address_is_taken() {
    let offer = datagram_to(Host { mac: US.mac, address: SOMEONE_ELSE });
    assert!(matches!(received(NO_ADDRESS, &offer).0, Received::Udp { .. }));
}
