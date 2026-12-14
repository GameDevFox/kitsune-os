//! The stack against Linux itself, on the other end of the test's virtual cable, as
//! `common` describes: Linux's `ping` and ARP, and its ordinary UDP sockets sending to
//! the stack's address and hearing from it. `ping` must be installed.

mod common;

use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use common::{LINUX_ADDRESS, LINUX_INTERFACE, TEST_INTERFACE};
use network::frame::{udp, Host, MAX_FRAME_BYTES};
use network::stack::{receive, Received};

const OUR_ADDRESS: [u8; 4] = [10, 77, 0, 2];
const PORT: u16 = 0x4B4A;
const PINGS: &str = "3";
const WAIT: Duration = Duration::from_secs(5);

#[test]
fn linux_pings_us_and_we_trade_datagrams() {
    if common::inside_namespace("linux_pings_us_and_we_trade_datagrams") {
        trade();
    }
}

fn trade() {
    common::connect();
    let (index, mac) = common::interface(TEST_INTERFACE);
    let (_, linux_mac) = common::interface(LINUX_INTERFACE);
    let us = Host { mac, address: OUR_ADDRESS };
    let socket = common::frame_socket(index);

    // The stack, answering what needs answering and passing on datagrams, until stopped.
    let stop = Arc::new(AtomicBool::new(false));
    let (datagrams, arrived) = mpsc::channel();
    let answerer = {
        let (socket, stop) = (socket.try_clone().unwrap(), stop.clone());
        std::thread::spawn(move || {
            let mut reply = [0; MAX_FRAME_BYTES];
            while !stop.load(Ordering::Relaxed) {
                let Some(frame) = common::receive_frame(&socket) else { continue };
                match receive(us, &frame, &mut reply) {
                    Received::Answered(length) => {
                        socket.send(&reply[..length]).unwrap();
                    }
                    Received::Udp { from, datagram } => datagrams.send((from, datagram.source_port, datagram.payload.to_vec())).unwrap(),
                    Received::Ignored => {}
                }
            }
        })
    };

    // Linux has to find our MAC by ARP before it can send the first ping.
    let ours = Ipv4Addr::from(OUR_ADDRESS).to_string();
    let status = Command::new("ping").args(["-c", PINGS, "-i", "0.2", "-W", "2", &ours]).status().expect("ping must be installed");
    assert!(status.success(), "every ping was answered");

    let linux = UdpSocket::bind((Ipv4Addr::from(LINUX_ADDRESS), 0)).unwrap();
    linux.set_read_timeout(Some(WAIT)).unwrap();
    linux.send_to(b"to you", (Ipv4Addr::from(OUR_ADDRESS), PORT)).unwrap();
    let (from, from_port, payload) = arrived.recv_timeout(WAIT).expect("the datagram arrived");
    assert_eq!(from, Host { mac: linux_mac, address: LINUX_ADDRESS });
    assert_eq!(payload, b"to you");

    // And back, to where it came from, which an ordinary socket takes.
    let mut frame = [0; MAX_FRAME_BYTES];
    let length = udp(us, from, PORT, from_port, b"and back", &mut frame);
    socket.send(&frame[..length]).unwrap();
    let mut received = [0; MAX_FRAME_BYTES];
    let (length, sender) = linux.recv_from(&mut received).expect("Linux took the reply");
    assert_eq!(&received[..length], b"and back");
    assert_eq!(sender, SocketAddrV4::new(Ipv4Addr::from(OUR_ADDRESS), PORT).into());

    stop.store(true, Ordering::Relaxed);
    answerer.join().unwrap();
}
