//! ARP (RFC 826): how a machine on an Ethernet network finds the MAC address that goes
//! with an IPv4 one. It broadcasts a request naming the address, and whoever has it
//! answers, straight to the MAC the request came from. This only answers: everything
//! the kernel sends is a reply, or a broadcast, so it never has to ask.

use crate::frame::{ethernet_header, Host, ETHERNET_HEADER_BYTES, ETHERTYPE_ARP, ETHERTYPE_IPV4, MIN_FRAME_BYTES, UNSPECIFIED_ADDRESS};

const HARDWARE_ETHERNET: u16 = 1;
const MAC_BYTES: u8 = 6;
const IPV4_ADDRESS_BYTES: u8 = 4;
const OPERATION_REQUEST: u16 = 1;
const OPERATION_REPLY: u16 = 2;
const MESSAGE_BYTES: usize = 28;

/// If `frame` asks who has `us`'s address, writes the answer into `reply` and returns its
/// length. A host with no address yet answers nothing.
pub fn answer(us: Host, frame: &[u8], reply: &mut [u8]) -> Option<usize> {
    let request = frame.get(ETHERNET_HEADER_BYTES..ETHERNET_HEADER_BYTES + MESSAGE_BYTES)?;
    let valid = frame[12..14] == ETHERTYPE_ARP.to_be_bytes()
        && request[0..2] == HARDWARE_ETHERNET.to_be_bytes()
        && request[2..4] == ETHERTYPE_IPV4.to_be_bytes()
        && request[4] == MAC_BYTES
        && request[5] == IPV4_ADDRESS_BYTES
        && request[6..8] == OPERATION_REQUEST.to_be_bytes()
        && request[24..28] == us.address
        && us.address != UNSPECIFIED_ADDRESS;
    if !valid {
        return None;
    }
    let (asker_mac, asker_address) = (&request[8..14], &request[14..18]);
    let reply = &mut reply[..MIN_FRAME_BYTES];
    reply.fill(0);
    ethernet_header(asker_mac.try_into().unwrap(), us.mac, ETHERTYPE_ARP, reply);
    let message = &mut reply[ETHERNET_HEADER_BYTES..ETHERNET_HEADER_BYTES + MESSAGE_BYTES];
    // The same kinds and lengths of address as the request.
    message[0..6].copy_from_slice(&request[0..6]);
    message[6..8].copy_from_slice(&OPERATION_REPLY.to_be_bytes());
    message[8..14].copy_from_slice(&us.mac);
    message[14..18].copy_from_slice(&us.address);
    message[18..24].copy_from_slice(asker_mac);
    message[24..28].copy_from_slice(asker_address);
    Some(MIN_FRAME_BYTES)
}
