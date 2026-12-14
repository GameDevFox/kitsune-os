//! The DHCP client against a real server: dnsmasq on Linux's end of the test's virtual
//! cable, as `common` describes. `dnsmasq` must be installed.

mod common;

use std::process::{Child, Command};
use std::time::{Duration, Instant};

use common::{LINUX_ADDRESS, LINUX_INTERFACE, TEST_INTERFACE};
use network::dhcp::{Client, CLIENT_PORT, MESSAGE_BYTES, SERVER_PORT};
use network::frame::{udp_broadcast, udp_payload, MAX_FRAME_BYTES};

const RANGE: std::ops::RangeInclusive<u8> = 50..=60;
const LEASE_SECONDS: u32 = 12 * 60 * 60;
/// dnsmasq answers in well under a second; this allows for a slow machine.
const GIVE_UP: Duration = Duration::from_secs(20);

#[test]
fn a_real_server_gives_an_address() {
    if common::inside_namespace("a_real_server_gives_an_address") {
        get_an_address();
    }
}

/// Stops dnsmasq however the test ends.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start_server() -> Server {
    common::connect();
    let leases = std::env::temp_dir().join(format!("network-dhcp-test-{}.leases", std::process::id()));
    let child = Command::new("dnsmasq")
        .args(["--no-daemon", "--conf-file=/dev/null", "--bind-interfaces", "--no-resolv", "--port=0", "--pid-file="])
        .arg(format!("--interface={LINUX_INTERFACE}"))
        .arg(format!("--dhcp-range=10.77.0.{},10.77.0.{},{LEASE_SECONDS}", RANGE.start(), RANGE.end()))
        .arg(format!("--dhcp-leasefile={}", leases.display()))
        .spawn()
        .expect("dnsmasq must be installed for this test");
    Server(child)
}

fn get_an_address() {
    let _server = start_server();
    let (index, mac) = common::interface(TEST_INTERFACE);
    let socket = common::frame_socket(index);
    let mut client = Client::new(mac, std::process::id());
    let started = Instant::now();
    let now = || started.elapsed().as_micros() as u64;
    let mut message = [0; MESSAGE_BYTES];
    let mut frame = [0; MAX_FRAME_BYTES];
    let lease = loop {
        assert!(started.elapsed() < GIVE_UP, "no lease from dnsmasq");
        if let Some(length) = client.poll(now(), &mut message) {
            let length = udp_broadcast(mac, CLIENT_PORT, SERVER_PORT, &message[..length], &mut frame);
            socket.send(&frame[..length]).unwrap();
        }
        let Some(received) = common::receive_frame(&socket) else { continue };
        if let Some(lease) = udp_payload(&received, CLIENT_PORT).and_then(|payload| client.receive(payload, now())) {
            break lease;
        }
    };
    let [a, b, c, last] = lease.address;
    assert_eq!([a, b, c], [10, 77, 0]);
    assert!(RANGE.contains(&last), "{:?} is outside the range dnsmasq hands out", lease.address);
    assert_eq!(lease.server, LINUX_ADDRESS);
    assert_eq!(lease.lease_seconds, LEASE_SECONDS);
    assert_eq!(lease.subnet_mask, Some([255, 255, 255, 0]));
    assert_eq!(lease.router, Some(LINUX_ADDRESS), "dnsmasq names itself the router by default");
    println!("dnsmasq leased {:?} in {} ms", lease.address, started.elapsed().as_millis());
}
