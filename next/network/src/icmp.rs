//! Answering pings: ICMP echo requests (RFC 792). The reply carries back the request's
//! identifier, sequence number and data unchanged, which is how `ping` matches it to
//! its request and times it.

use crate::frame::{internet_checksum, ipv4_frame, Host, Packet, IPV4_PAYLOAD_OFFSET, PROTOCOL_ICMP};

const ECHO_REPLY: u8 = 0;
const ECHO_REQUEST: u8 = 8;
/// The type, code, checksum, identifier and sequence number.
const ECHO_HEADER_BYTES: usize = 8;

/// If `packet` is an echo request to `us`'s own address, writes the reply into `reply` and
/// returns its length. A ping to a broadcast address isn't answered, as Linux doesn't
/// answer one either: every host replying at once is how a flood starts.
pub fn echo_reply(us: Host, packet: &Packet, reply: &mut [u8]) -> Option<usize> {
    let request = packet.payload;
    let valid = packet.protocol == PROTOCOL_ICMP
        && packet.destination == us.address
        && request.len() >= ECHO_HEADER_BYTES
        && request[0] == ECHO_REQUEST
        && request[1] == 0
        && internet_checksum(request) == 0;
    if !valid {
        return None;
    }
    let length = ipv4_frame(us, packet.source, PROTOCOL_ICMP, request.len(), reply);
    let echo = &mut reply[IPV4_PAYLOAD_OFFSET..IPV4_PAYLOAD_OFFSET + request.len()];
    echo.copy_from_slice(request);
    echo[0] = ECHO_REPLY;
    echo[2..4].fill(0);
    let checksum = internet_checksum(echo);
    echo[2..4].copy_from_slice(&checksum.to_be_bytes());
    Some(length)
}
