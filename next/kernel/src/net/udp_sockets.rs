//! The network's UDP sockets, and DHCP's, in storage that lasts as long as the kernel: the
//! console's output and input, and transfers into memory.

use core::ptr::addr_of_mut;

use network::console::{INPUT_PORT, OUTPUT_PORT};
use network::frame::MAX_UDP_PAYLOAD_BYTES;
use network::transfer;
use smoltcp::iface::{SocketHandle, SocketSet, SocketStorage};
use smoltcp::socket::{dhcpv4, udp};

// Socket buffers, in datagrams and bytes. Transfer datagrams are handed on as each arrives,
// so their socket needn't hold the uploader's 128 chunks in flight.
const SOCKETS: usize = 4 + super::web::CONNECTIONS;
const OUTPUT_DATAGRAMS: usize = 16;
const INPUT_DATAGRAMS: usize = 16;
const TRANSFER_DATAGRAMS: usize = 16;
const STATUS_DATAGRAMS: usize = 8;
const STATUS_BYTES: usize = 64;

// The sockets' storage, for as long as the kernel runs. Only `start` takes it, once.
static mut SOCKET_STORAGE: [SocketStorage<'static>; SOCKETS] = [SocketStorage::EMPTY; SOCKETS];
static mut OUTPUT_METADATA: [udp::PacketMetadata; OUTPUT_DATAGRAMS] = [udp::PacketMetadata::EMPTY; OUTPUT_DATAGRAMS];
static mut OUTPUT_PAYLOAD: [u8; OUTPUT_DATAGRAMS * MAX_UDP_PAYLOAD_BYTES] = [0; OUTPUT_DATAGRAMS * MAX_UDP_PAYLOAD_BYTES];
static mut INPUT_METADATA: [udp::PacketMetadata; INPUT_DATAGRAMS] = [udp::PacketMetadata::EMPTY; INPUT_DATAGRAMS];
static mut INPUT_PAYLOAD: [u8; INPUT_DATAGRAMS * MAX_UDP_PAYLOAD_BYTES] = [0; INPUT_DATAGRAMS * MAX_UDP_PAYLOAD_BYTES];
static mut TRANSFER_METADATA: [udp::PacketMetadata; TRANSFER_DATAGRAMS] = [udp::PacketMetadata::EMPTY; TRANSFER_DATAGRAMS];
static mut TRANSFER_PAYLOAD: [u8; TRANSFER_DATAGRAMS * MAX_UDP_PAYLOAD_BYTES] = [0; TRANSFER_DATAGRAMS * MAX_UDP_PAYLOAD_BYTES];
static mut STATUS_METADATA: [udp::PacketMetadata; STATUS_DATAGRAMS] = [udp::PacketMetadata::EMPTY; STATUS_DATAGRAMS];
static mut STATUS_PAYLOAD: [u8; STATUS_DATAGRAMS * STATUS_BYTES] = [0; STATUS_DATAGRAMS * STATUS_BYTES];

/// All of an array, as a slice.
fn whole<T, const N: usize>(array: &'static mut [T; N]) -> &'static mut [T] {
    array
}

/// A socket bound to `port`, receiving into the first pair of buffers and sending from
/// the second.
fn udp_socket(
    port: u16,
    receive: (&'static mut [udp::PacketMetadata], &'static mut [u8]),
    send: (&'static mut [udp::PacketMetadata], &'static mut [u8]),
) -> udp::Socket<'static> {
    let mut socket = udp::Socket::new(udp::PacketBuffer::new(receive.0, receive.1), udp::PacketBuffer::new(send.0, send.1));
    socket.bind(port).expect("each port is bound once, and none is 0");
    socket
}

/// Where `create` put each socket.
pub struct Handles {
    pub dhcp: SocketHandle,
    pub output: SocketHandle,
    pub input: SocketHandle,
    pub transfer: SocketHandle,
}

/// Makes the socket set, with room for the web server's too, and adds the UDP and DHCP
/// sockets to it. Call it once, at boot.
pub fn create() -> (SocketSet<'static>, Handles) {
    // SAFETY: called once, at boot, so nothing else holds these.
    let (storage, output, input, transfer, status) = unsafe {
        (
            whole(&mut *addr_of_mut!(SOCKET_STORAGE)),
            (whole(&mut *addr_of_mut!(OUTPUT_METADATA)), whole(&mut *addr_of_mut!(OUTPUT_PAYLOAD))),
            (whole(&mut *addr_of_mut!(INPUT_METADATA)), whole(&mut *addr_of_mut!(INPUT_PAYLOAD))),
            (whole(&mut *addr_of_mut!(TRANSFER_METADATA)), whole(&mut *addr_of_mut!(TRANSFER_PAYLOAD))),
            (whole(&mut *addr_of_mut!(STATUS_METADATA)), whole(&mut *addr_of_mut!(STATUS_PAYLOAD))),
        )
    };
    let mut sockets = SocketSet::new(storage);
    let handles = Handles {
        dhcp: sockets.add(dhcpv4::Socket::new()),
        output: sockets.add(udp_socket(OUTPUT_PORT, (&mut [], &mut []), output)),
        input: sockets.add(udp_socket(INPUT_PORT, input, (&mut [], &mut []))),
        transfer: sockets.add(udp_socket(transfer::PORT, transfer, status)),
    };
    (sockets, handles)
}
