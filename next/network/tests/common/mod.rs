//! A network of the test's own, needing no root: a namespace holding a virtual cable, with
//! Linux on one end, at `LINUX_ADDRESS`, and the code under test on the other, sending and
//! receiving whole Ethernet frames as the kernel does, through a packet socket. An
//! ordinary socket on an interface with no address sends from another interface's.
//! `unshare` and `ip` must be installed.
#![allow(dead_code, reason = "each test uses only some of these")]

use std::mem::MaybeUninit;
use std::process::Command;
use std::time::Duration;

use network::frame::{MacAddress, MAX_FRAME_BYTES};
use socket2::{Domain, Protocol, SockAddr, Socket, Type};

/// Set when the test is running inside its namespace.
const INSIDE: &str = "NETWORK_TEST_INSIDE";
pub const LINUX_INTERFACE: &str = "server0";
pub const TEST_INTERFACE: &str = "client0";
pub const LINUX_ADDRESS: [u8; 4] = [10, 77, 0, 1];
const LINUX_ADDRESS_WITH_PREFIX: &str = "10.77.0.1/24";
const RECEIVE_WAIT: Duration = Duration::from_millis(50);

/// Whether this is the copy of test `name` running inside its namespace. If not, runs
/// that copy, waits for it, and fails if it did.
pub fn inside_namespace(name: &str) -> bool {
    if std::env::var_os(INSIDE).is_some() {
        return true;
    }
    let test = std::env::current_exe().unwrap();
    let status = Command::new("unshare")
        .arg("-rn")
        .arg(test)
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(INSIDE, "1")
        .status()
        .expect("unshare, from util-linux, must be installed for this test");
    assert!(status.success(), "the test inside its namespace failed");
    false
}

pub fn run(program: &str, arguments: &[&str]) {
    let status = Command::new(program).args(arguments).status().unwrap_or_else(|error| panic!("{program} must be installed: {error}"));
    assert!(status.success(), "{program} {arguments:?} failed");
}

/// Plugs in the cable, and gives Linux's end its address.
pub fn connect() {
    run("ip", &["link", "add", LINUX_INTERFACE, "type", "veth", "peer", "name", TEST_INTERFACE]);
    run("ip", &["addr", "add", LINUX_ADDRESS_WITH_PREFIX, "dev", LINUX_INTERFACE]);
    run("ip", &["link", "set", LINUX_INTERFACE, "up"]);
    run("ip", &["link", "set", TEST_INTERFACE, "up"]);
}

/// An interface's index and MAC address, from `ip`, as `/sys` still shows the namespace
/// the test started in.
pub fn interface(name: &str) -> (i32, MacAddress) {
    let output = Command::new("ip").args(["-o", "link", "show", name]).output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let index = text.split(':').next().unwrap().trim().parse().unwrap();
    let address = text.split_whitespace().skip_while(|word| *word != "link/ether").nth(1).expect("the interface has a MAC address");
    let bytes: Vec<u8> = address.split(':').map(|byte| u8::from_str_radix(byte, 16).unwrap()).collect();
    (index, bytes.try_into().unwrap())
}

/// Linux's `AF_PACKET` and `ETH_P_ALL`, for a socket that sees every frame.
const PACKET_FAMILY: u16 = 17;
const ALL_PROTOCOLS: u16 = 0x0003;

/// A packet socket on one interface, sending and receiving whole frames. It also sees
/// the frames it sends, as Linux shows a packet socket both directions.
pub fn frame_socket(index: i32) -> Socket {
    let protocol = Protocol::from(i32::from(ALL_PROTOCOLS.to_be()));
    let socket = Socket::new(Domain::PACKET, Type::RAW, Some(protocol)).expect("root in the namespace can open a packet socket");
    // Linux's `struct sockaddr_ll`: the family, protocol and interface; the rest is only
    // for sending without a header, which this doesn't.
    let mut link = [0u8; 20];
    link[0..2].copy_from_slice(&PACKET_FAMILY.to_ne_bytes());
    link[2..4].copy_from_slice(&ALL_PROTOCOLS.to_be_bytes());
    link[4..8].copy_from_slice(&index.to_ne_bytes());
    // SAFETY: the storage is zeroed and large enough, and the bytes copied in are a
    // `sockaddr_ll` of the length given.
    let (_, address) = unsafe {
        SockAddr::try_init(|storage, length| {
            std::ptr::copy_nonoverlapping(link.as_ptr(), storage.cast::<u8>(), link.len());
            *length = link.len() as _;
            Ok(())
        })
    }
    .unwrap();
    socket.bind(&address).unwrap();
    socket.set_read_timeout(Some(RECEIVE_WAIT)).unwrap();
    socket
}

/// The next frame, or `None` if none came within a short wait.
pub fn receive_frame(socket: &Socket) -> Option<Vec<u8>> {
    let mut received = [MaybeUninit::new(0); MAX_FRAME_BYTES];
    let length = socket.recv(&mut received).ok()?;
    // SAFETY: `recv` filled this much.
    Some(received[..length].iter().map(|byte| unsafe { byte.assume_init() }).collect())
}
