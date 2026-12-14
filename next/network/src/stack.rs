//! What to do with a frame that's arrived: answer it, pass on the UDP datagram in it, or
//! drop it. Answers go back to the MAC the frame came from, which is the sender's on
//! this network, or a router's for one beyond it, so nothing needs looking up.

use crate::frame::{ipv4, udp_datagram, Datagram, Host, BROADCAST_MAC, LIMITED_BROADCAST_ADDRESS, UNSPECIFIED_ADDRESS};
use crate::{arp, icmp};

#[derive(Debug, PartialEq, Eq)]
pub enum Received<'a> {
    /// The frame needed an answer, an ARP reply or a ping's echo, and `reply` holds it,
    /// this long, ready to send.
    Answered(usize),
    /// A UDP datagram, and who sent it.
    Udp { from: Host, datagram: Datagram<'a> },
    /// Not for us, or nothing we take.
    Ignored,
}

/// Handles `frame` for `us`. A host with no address yet takes IPv4 to any address, as a
/// DHCP server may send its offer to the address it's offering; one with an address takes
/// only what's sent to it or broadcast.
pub fn receive<'a>(us: Host, frame: &'a [u8], reply: &mut [u8]) -> Received<'a> {
    let Some(destination) = frame.get(0..6) else { return Received::Ignored };
    if destination != us.mac && destination != BROADCAST_MAC {
        return Received::Ignored;
    }
    if let Some(length) = arp::answer(us, frame, reply) {
        return Received::Answered(length);
    }
    let Some(packet) = ipv4(frame) else { return Received::Ignored };
    let for_us = us.address == UNSPECIFIED_ADDRESS || packet.destination == us.address || packet.destination == LIMITED_BROADCAST_ADDRESS;
    if !for_us {
        return Received::Ignored;
    }
    if let Some(length) = icmp::echo_reply(us, &packet, reply) {
        return Received::Answered(length);
    }
    match udp_datagram(&packet) {
        Some(datagram) => Received::Udp { from: packet.source, datagram },
        None => Received::Ignored,
    }
}

#[cfg(test)]
mod tests;
