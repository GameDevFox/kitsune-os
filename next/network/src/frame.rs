//! Ethernet frames, and the IPv4 and UDP inside them.

pub type MacAddress = [u8; 6];
pub type Ipv4Address = [u8; 4];

pub const BROADCAST_MAC: MacAddress = [0xFF; 6];
pub(crate) const ETHERTYPE_IPV4: u16 = 0x0800;
pub(crate) const ETHERTYPE_ARP: u16 = 0x0806;
pub(crate) const ETHERNET_HEADER_BYTES: usize = 14;
/// The shortest frame Ethernet carries, before the checksum the hardware adds. Anything
/// shorter is padded with zeros.
pub const MIN_FRAME_BYTES: usize = 60;
/// The longest frame without the checksum: a 1500-byte packet and its header.
pub const MAX_FRAME_BYTES: usize = 1514;

/// Version 4, with a 5-word header, which means no options.
const IPV4_VERSION_AND_LENGTH: u8 = 0x45;
const IPV4_HEADER_BYTES: usize = 20;
const IPV4_VERSION: u8 = 4;
/// The header's length is in the low 4 bits of its first byte, in 4-byte words.
const IPV4_HEADER_WORDS_MASK: u8 = 0xF;
const IPV4_WORD_BYTES: usize = 4;
const IPV4_MORE_FRAGMENTS: u16 = 1 << 13;
const IPV4_FRAGMENT_OFFSET_MASK: u16 = 0x1FFF;
const DEFAULT_TIME_TO_LIVE: u8 = 64;
pub(crate) const PROTOCOL_ICMP: u8 = 1;
const PROTOCOL_UDP: u8 = 17;
const UDP_HEADER_BYTES: usize = 8;
/// Where the payload of a packet built here starts, after headers of the usual lengths.
pub(crate) const IPV4_PAYLOAD_OFFSET: usize = ETHERNET_HEADER_BYTES + IPV4_HEADER_BYTES;
/// A host with no address yet sends from 0.0.0.0, as DHCP does.
pub const UNSPECIFIED_ADDRESS: Ipv4Address = [0; 4];
/// The broadcast that stays on this network: every host hears it, and no router passes it on.
pub const LIMITED_BROADCAST_ADDRESS: Ipv4Address = [255; 4];

/// The most a UDP datagram built here can carry.
pub const MAX_UDP_PAYLOAD_BYTES: usize = MAX_FRAME_BYTES - IPV4_PAYLOAD_OFFSET - UDP_HEADER_BYTES;

/// A machine on this network, by both of its addresses: the MAC that frames go to, and the
/// IPv4 address that packets inside them do. An address of 0.0.0.0 means it has none yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Host {
    pub mac: MacAddress,
    pub address: Ipv4Address,
}

/// Every machine on this network.
pub const EVERYONE: Host = Host { mac: BROADCAST_MAC, address: LIMITED_BROADCAST_ADDRESS };

/// Writes an Ethernet header to `destination` from `source`, for a frame carrying
/// `ethertype`, into the start of `frame`.
pub(crate) fn ethernet_header(destination: MacAddress, source: MacAddress, ethertype: u16, frame: &mut [u8]) {
    frame[0..6].copy_from_slice(&destination);
    frame[6..12].copy_from_slice(&source);
    frame[12..14].copy_from_slice(&ethertype.to_be_bytes());
}

/// Starts a frame carrying an IPv4 packet of `payload_bytes` from `from` to `to`: zeroes
/// it, writes the Ethernet and IPv4 headers, and returns its length, padded to the
/// minimum. The payload goes at `IPV4_PAYLOAD_OFFSET`.
pub(crate) fn ipv4_frame(from: Host, to: Host, protocol: u8, payload_bytes: usize, frame: &mut [u8]) -> usize {
    let ip_bytes = IPV4_HEADER_BYTES + payload_bytes;
    let length = (ETHERNET_HEADER_BYTES + ip_bytes).max(MIN_FRAME_BYTES);
    let frame = &mut frame[..length];
    frame.fill(0);
    ethernet_header(to.mac, from.mac, ETHERTYPE_IPV4, frame);
    let ip = &mut frame[ETHERNET_HEADER_BYTES..IPV4_PAYLOAD_OFFSET];
    ip[0] = IPV4_VERSION_AND_LENGTH;
    // The service type, identification, flags and fragment offset all stay 0.
    ip[2..4].copy_from_slice(&(ip_bytes as u16).to_be_bytes());
    ip[8] = DEFAULT_TIME_TO_LIVE;
    ip[9] = protocol;
    ip[12..16].copy_from_slice(&from.address);
    ip[16..20].copy_from_slice(&to.address);
    let checksum = internet_checksum(ip);
    ip[10..12].copy_from_slice(&checksum.to_be_bytes());
    length
}

/// Builds a frame that carries `payload` from `source_port` on `from` to
/// `destination_port` on `to`, and returns how many bytes of `frame` it filled.
///
/// Panics if `payload` is longer than `MAX_UDP_PAYLOAD_BYTES` or `frame` is too short to
/// hold it.
pub fn udp(from: Host, to: Host, source_port: u16, destination_port: u16, payload: &[u8], frame: &mut [u8]) -> usize {
    assert!(payload.len() <= MAX_UDP_PAYLOAD_BYTES, "a UDP payload must fit in one frame");
    let udp_bytes = UDP_HEADER_BYTES + payload.len();
    let length = ipv4_frame(from, to, PROTOCOL_UDP, udp_bytes, frame);
    let udp = &mut frame[IPV4_PAYLOAD_OFFSET..IPV4_PAYLOAD_OFFSET + udp_bytes];
    udp[0..2].copy_from_slice(&source_port.to_be_bytes());
    udp[2..4].copy_from_slice(&destination_port.to_be_bytes());
    udp[4..6].copy_from_slice(&(udp_bytes as u16).to_be_bytes());
    // A UDP checksum of 0 means none was computed, which IPv4 allows.
    udp[UDP_HEADER_BYTES..].copy_from_slice(payload);
    length
}

/// Builds a frame that carries `payload` to every host on this network, from one with no
/// address yet. It needs no address, so it can be sent before there's any way to get
/// one, as a DHCP request is.
pub fn udp_broadcast(source: MacAddress, source_port: u16, destination_port: u16, payload: &[u8], frame: &mut [u8]) -> usize {
    let from = Host { mac: source, address: UNSPECIFIED_ADDRESS };
    udp(from, EVERYONE, source_port, destination_port, payload, frame)
}

/// An IPv4 packet, as read from a frame.
#[derive(Debug, PartialEq, Eq)]
pub struct Packet<'a> {
    /// Where it came from: the frame's sender, which is a router's MAC if the packet came
    /// from another network, and the packet's own source address.
    pub source: Host,
    pub destination: Ipv4Address,
    pub protocol: u8,
    /// What follows the header, as far as the packet's length says.
    pub payload: &'a [u8],
}

/// The IPv4 packet in `frame`, if it holds a whole one. Fragments are refused, as a piece
/// of a packet isn't one. The header's checksum is checked.
pub fn ipv4(frame: &[u8]) -> Option<Packet<'_>> {
    let ip = frame.get(ETHERNET_HEADER_BYTES..)?;
    if frame[12..14] != ETHERTYPE_IPV4.to_be_bytes() || ip.len() < IPV4_HEADER_BYTES {
        return None;
    }
    let header_bytes = usize::from(ip[0] & IPV4_HEADER_WORDS_MASK) * IPV4_WORD_BYTES;
    let total_bytes = usize::from(u16::from_be_bytes([ip[2], ip[3]]));
    let fragment = u16::from_be_bytes([ip[6], ip[7]]) & (IPV4_MORE_FRAGMENTS | IPV4_FRAGMENT_OFFSET_MASK);
    let valid = ip[0] >> 4 == IPV4_VERSION
        && header_bytes >= IPV4_HEADER_BYTES
        && total_bytes >= header_bytes
        && total_bytes <= ip.len()
        && fragment == 0
        && internet_checksum(&ip[..header_bytes]) == 0;
    if !valid {
        return None;
    }
    let mac = frame[6..12].try_into().unwrap();
    Some(Packet {
        source: Host { mac, address: ip[12..16].try_into().unwrap() },
        destination: ip[16..20].try_into().unwrap(),
        protocol: ip[9],
        payload: &ip[header_bytes..total_bytes],
    })
}

/// A UDP datagram, as read from a packet.
#[derive(Debug, PartialEq, Eq)]
pub struct Datagram<'a> {
    pub source_port: u16,
    pub destination_port: u16,
    pub payload: &'a [u8],
}

/// The UDP datagram in `packet`, if it holds a whole one. The UDP checksum isn't checked,
/// as it may be absent and the Ethernet checksum has already covered the frame.
pub fn udp_datagram<'a>(packet: &Packet<'a>) -> Option<Datagram<'a>> {
    let udp = packet.payload;
    if packet.protocol != PROTOCOL_UDP || udp.len() < UDP_HEADER_BYTES {
        return None;
    }
    let udp_bytes = usize::from(u16::from_be_bytes([udp[4], udp[5]]));
    if udp_bytes < UDP_HEADER_BYTES || udp_bytes > udp.len() {
        return None;
    }
    Some(Datagram {
        source_port: u16::from_be_bytes([udp[0], udp[1]]),
        destination_port: u16::from_be_bytes([udp[2], udp[3]]),
        payload: &udp[UDP_HEADER_BYTES..udp_bytes],
    })
}

/// The payload of a UDP datagram for `port`, if `frame` holds one, from any sender to
/// any address.
pub fn udp_payload(frame: &[u8], port: u16) -> Option<&[u8]> {
    let datagram = udp_datagram(&ipv4(frame)?)?;
    (datagram.destination_port == port).then_some(datagram.payload)
}

/// The checksum IPv4 headers carry: the ones' complement of the ones' complement sum of
/// the 16-bit words. A header holding its own checksum sums to 0xFFFF.
pub fn internet_checksum(bytes: &[u8]) -> u16 {
    let mut sum: u32 = bytes.chunks(2).map(|pair| u32::from(u16::from_be_bytes([pair[0], *pair.get(1).unwrap_or(&0)]))).sum();
    while sum > u32::from(u16::MAX) {
        sum = (sum & u32::from(u16::MAX)) + (sum >> 16);
    }
    !(sum as u16)
}

#[cfg(test)]
mod tests;
