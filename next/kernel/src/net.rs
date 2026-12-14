//! The network, through smoltcp, which answers ARP and pings, gets an address by DHCP, and
//! runs the sockets below on the GENET controller, `board::ethernet`, or the Wi-Fi chip, as
//! `carrier` chooses.
//!
//! The console runs over UDP: everything printed goes out to `OUTPUT_PORT`, a line to a
//! datagram, each with the header `network::console` describes, and datagrams to
//! `INPUT_PORT` are taken as input, as if they'd come over serial. Output is broadcast
//! until a host sends input, and then goes only to it. Until DHCP gives an address, which
//! smoltcp needs to send anything, output is held, up to `HELD_BYTES`, and sent once there
//! is one. Fast transfers into memory arrive on `transfer::PORT`, as `network::transfer`
//! describes.
//!
//! The `network` crate's own ARP, DHCP and framing, which did this before smoltcp, stay
//! there with their tests, for later use.

use core::cell::UnsafeCell;

use network::console::{header, Listener, HEADER_BYTES, INPUT_PORT, OUTPUT_PORT};
use network::frame::{Host, Ipv4Address, MacAddress, BROADCAST_MAC, MAX_FRAME_BYTES, MAX_UDP_PAYLOAD_BYTES};
use network::transfer::{self, Area};
use smoltcp::iface::{Config, Interface, PollIngressSingleResult, SocketHandle, SocketSet};
use smoltcp::socket::{dhcpv4, udp};
use smoltcp::time::Instant;
use smoltcp::wire::{EthernetAddress, HardwareAddress, IpAddress, IpCidr, IpEndpoint, Ipv4Cidr};

use crate::board::ethernet::{Error, Ethernet};

mod carrier;
mod device;
mod report;
mod udp_sockets;
mod web;

use device::{Carrier, Device};
pub use carrier::{status, Status};
use report::Described;
pub use report::{check, report};
use crate::{board, devices, time};

/// The most a datagram of input can hold.
pub const MAX_INPUT_BYTES: usize = MAX_UDP_PAYLOAD_BYTES;
/// How often the links are checked, and the carrier chosen, as each check is two MDIO
/// reads, about 50 us.
const LINK_CHECK_MICROSECONDS: u32 = 1_000_000;
/// Console output kept until there's an address to send it from: the boot's lines.
const HELD_BYTES: usize = 16 * 1024;
/// How long a transfer may go quiet before the animation carries on without it.
const TRANSFER_STALL_MICROSECONDS: u32 = 2_000_000;

/// What DHCP gave, for printing.
#[derive(Clone, Copy)]
struct Lease {
    address: Ipv4Cidr,
    server: core::net::Ipv4Addr,
    router: Option<core::net::Ipv4Addr>,
}

struct Network {
    device: Device,
    interface: Interface,
    sockets: SocketSet<'static>,
    dhcp: SocketHandle,
    output_socket: SocketHandle,
    input_socket: SocketHandle,
    transfer_socket: SocketHandle,
    web: web::Server,
    /// The console's recent output, for the page.
    console: web::Console,
    /// What the page typed, waiting for `receive` to hand on.
    page_input: [u8; MAX_INPUT_BYTES],
    page_input_length: usize,
    /// The MAC address in use, the cable's or Wi-Fi's, and the cable's own.
    mac: MacAddress,
    cable_mac: MacAddress,
    /// Whether the carrier's changed since `report` last said.
    carried_news: bool,
    /// The next datagram of output: its header, then what's waiting to go out.
    output: [u8; MAX_UDP_PAYLOAD_BYTES],
    output_length: usize,
    /// This boot's number, and the next datagram's, for the header.
    boot: u16,
    sequence: u16,
    /// Output from before there was an address, and how much didn't fit.
    held: [u8; HELD_BYTES],
    held_length: usize,
    held_lost: usize,
    last_link_check: u32,
    /// When the controller started, and whether the cable had a link at the last check.
    started_at: u32,
    cable_link: bool,
    /// Datagrams of console input since boot.
    input: u32,
    lease: Option<Lease>,
    /// A lease got since `report` last printed one.
    news: Option<Lease>,
    /// Who the console's output goes to, and whether that's changed since `report` last
    /// said.
    listener: Listener,
    new_listener: bool,
    transfer: transfer::Receiver,
    /// When the current transfer started and was last heard from, and whether it has
    /// finished since `report` last said.
    transfer_started: u32,
    transfer_heard: u32,
    transfer_finished: bool,
}

/// The memory a transfer can fill.
struct Areas;

impl transfer::Memory for Areas {
    fn area(&mut self, area: Area) -> &mut [u8] {
        match area {
            Area::Upload => board::upload_memory(),
        }
    }
}

struct Shared(UnsafeCell<Option<Network>>);

// SAFETY: the kernel runs on one core with interrupts masked, so nothing can use this
// at the same time. Nothing here prints, so the console never calls back in while it's
// borrowed. That must change if any of those does.
unsafe impl Sync for Shared {}

static NETWORK: Shared = Shared(UnsafeCell::new(None));

fn network() -> Option<&'static mut Network> {
    // SAFETY: see `Shared`, and no caller keeps this across another call to it.
    unsafe { (*NETWORK.0.get()).as_mut() }
}

fn now() -> Instant {
    Instant::from_micros(time::uptime_microseconds() as i64)
}

/// Starts the controller, if the device tree has one, and prints what came of it. An
/// optional device, so there's no fallback without a tree.
pub fn start() {
    let Some((base, mac, phy_address)) = devices::ethernet() else {
        println!("Ethernet: not in the device tree, so off.");
        return;
    };
    let mut ethernet = match Ethernet::start(base, mac, phy_address) {
        Ok(ethernet) => ethernet,
        Err(Error::UnknownVersion(major, minor)) => return println!("Ethernet: not a GENET v5, but {major}.{minor}, so off."),
        Err(error) => return println!("Ethernet: failed to start: {error:?}."),
    };
    let link = ethernet.poll_link();
    let mut device = Device { ethernet, carrier: Carrier::Cable, received: [0; MAX_FRAME_BYTES], sending: [0; MAX_FRAME_BYTES], frames: 0, damaged: 0 };
    let mut config = Config::new(HardwareAddress::Ethernet(EthernetAddress(mac)));
    // The timer's low bits vary from boot to boot, which is all TCP's sequence numbers need.
    config.random_seed = u64::from(board::microseconds());
    let interface = Interface::new(config, &mut device, now());

    let (mut sockets, udp_sockets::Handles { dhcp, output: output_socket, input: input_socket, transfer: transfer_socket }) = udp_sockets::create();
    let web = web::Server::new(&mut sockets);

    let network = Network {
        device,
        interface,
        sockets,
        dhcp,
        output_socket,
        input_socket,
        transfer_socket,
        web,
        console: web::Console::new(),
        page_input: [0; MAX_INPUT_BYTES],
        page_input_length: 0,
        mac,
        cable_mac: mac,
        carried_news: false,
        output: [0; MAX_UDP_PAYLOAD_BYTES],
        output_length: HEADER_BYTES,
        // The timer's low bits at this point vary from boot to boot.
        boot: board::microseconds() as u16,
        sequence: 0,
        held: [0; HELD_BYTES],
        held_length: 0,
        held_lost: 0,
        last_link_check: board::microseconds(),
        started_at: board::microseconds(),
        cable_link: false,
        input: 0,
        lease: None,
        news: None,
        listener: Listener::default(),
        new_listener: false,
        transfer: transfer::Receiver::new(),
        transfer_started: 0,
        transfer_heard: 0,
        transfer_finished: false,
    };
    // SAFETY: see `Shared`. Nothing holds it yet.
    unsafe { *NETWORK.0.get() = Some(network) };
    match link {
        Ok(Some(link)) => println!("Ethernet: {}, console on UDP ports {OUTPUT_PORT} and {INPUT_PORT}, a web page on TCP port {}.", Described(link), web::PORT),
        Ok(None) => println!("Ethernet: no link yet."),
        Err(error) => println!("Ethernet: couldn't read the PHY: {error:?}."),
    }
}

/// Serves `page`'s files over HTTP, `web/pi/` as `network::bundle` packs them, from the
/// image region's slot for it.
pub fn serve_page(page: Option<&'static [u8]>) {
    if let Some(network) = network() {
        network.web.page = page;
    }
}

/// Adds console output to what goes out next, sending a datagram at the end of each line
/// or when one is full. Held while there's no address yet.
/// The address DHCP gave the kernel, if it has one yet.
pub fn write(bytes: &[u8]) {
    if let Some(network) = network() {
        network.write(bytes);
    }
}

/// Sends whatever output is waiting, such as echoed typing with no newline yet.
pub fn flush() {
    if let Some(network) = network() {
        network.flush();
    }
}

impl Network {
    fn address(&self) -> Option<Ipv4Address> {
        self.interface.ipv4_addr().map(|address| address.octets())
    }

    fn write(&mut self, bytes: &[u8]) {
        // The page gets everything, from before there's an address too.
        self.console.write(bytes);
        if self.address().is_none() {
            let room = &mut self.held[self.held_length..];
            let kept = bytes.len().min(room.len());
            room[..kept].copy_from_slice(&bytes[..kept]);
            self.held_length += kept;
            self.held_lost += bytes.len() - kept;
            return;
        }
        for &byte in bytes {
            self.output[self.output_length] = byte;
            self.output_length += 1;
            if byte == b'\n' || self.output_length == MAX_UDP_PAYLOAD_BYTES {
                self.flush();
            }
        }
    }

    fn flush(&mut self) {
        if self.output_length == HEADER_BYTES {
            return;
        }
        let Some(address) = self.address() else { return };
        self.output[..HEADER_BYTES].copy_from_slice(&header(self.boot, self.sequence));
        self.sequence = self.sequence.wrapping_add(1);
        let to = self.listener.destination(Host { mac: self.mac, address }).address;
        let endpoint = IpEndpoint::new(IpAddress::v4(to[0], to[1], to[2], to[3]), OUTPUT_PORT);
        // Lost output, such as when the socket's full, can't be reported without printing,
        // which would come back here.
        let _ = self.sockets.get_mut::<udp::Socket>(self.output_socket).send_slice(&self.output[..self.output_length], endpoint);
        self.output_length = HEADER_BYTES;
        // Sent straight away, as long stretches print without polling, such as the checks,
        // and their lines would otherwise fill the socket and be lost.
        self.interface.poll_egress(now(), &mut self.device, &mut self.sockets);
    }

    /// Lets smoltcp send and receive, and takes up any change from DHCP. Frames are taken
    /// in one at a time, each transfer datagram handed on as it comes, as a transfer sends
    /// a burst of chunks then asks for its status, and with every chunk taken in first the
    /// ask found the socket full, and the uploader waited 200 ms for each burst.
    fn poll(&mut self) {
        let now = now();
        self.interface.poll_maintenance(now);
        while !matches!(self.interface.poll_ingress_single(now, &mut self.device, &mut self.sockets), PollIngressSingleResult::None) {
            self.take_transfers();
        }
        let (page_input, page_input_length) = (&mut self.page_input, &mut self.page_input_length);
        // Typing that doesn't fit before `receive` hands it on is lost, as on a full UART.
        let mut typed = |bytes: &[u8]| {
            let room = &mut page_input[*page_input_length..];
            let kept = bytes.len().min(room.len());
            room[..kept].copy_from_slice(&bytes[..kept]);
            *page_input_length += kept;
        };
        self.web.poll(&mut self.sockets, &self.console, &mut typed);
        self.interface.poll_egress(now, &mut self.device, &mut self.sockets);
        self.take_dhcp();
    }

    fn take_dhcp(&mut self) {
        let event = match self.sockets.get_mut::<dhcpv4::Socket>(self.dhcp).poll() {
            Some(dhcpv4::Event::Configured(config)) => Some(Some(Lease { address: config.address, server: config.server.address, router: config.router })),
            Some(dhcpv4::Event::Deconfigured) => Some(None),
            None => None,
        };
        let Some(lease) = event else { return };
        self.set_lease(lease);
        if let Some(lease) = lease {
            self.news = Some(lease);
            let (held, length) = (self.held, core::mem::take(&mut self.held_length));
            self.write(&held[..length]);
            self.interface.poll_egress(now(), &mut self.device, &mut self.sockets);
        }
    }

    /// Takes up `lease`'s address and router, or with `None`, drops them.
    fn set_lease(&mut self, lease: Option<Lease>) {
        self.lease = lease;
        self.interface.update_ip_addrs(|addresses| {
            addresses.clear();
            if let Some(lease) = lease {
                addresses.push(IpCidr::Ipv4(lease.address)).expect("there's room for one address");
            }
        });
        match lease.and_then(|lease| lease.router) {
            Some(router) => {
                self.interface.routes_mut().add_default_ipv4_route(router).expect("there's room for one route");
            }
            None => {
                self.interface.routes_mut().remove_default_ipv4_route();
            }
        }
    }

    /// Takes in what's arrived for a transfer, answering each as it asks.
    fn take_transfers(&mut self) {
        let mut datagram = [0; MAX_UDP_PAYLOAD_BYTES];
        loop {
            let socket = self.sockets.get_mut::<udp::Socket>(self.transfer_socket);
            let Ok((length, metadata)) = socket.recv_slice(&mut datagram) else { return };
            let (was, session) = (self.transfer.state(), self.transfer.session());
            let status = self.transfer.receive(&datagram[..length], &mut Areas);
            let now = board::microseconds();
            self.transfer_heard = now;
            if self.transfer.session() != session {
                self.transfer_started = now;
            }
            if was == transfer::State::Receiving && self.transfer.state() != was {
                self.transfer_finished = true;
            }
            if let Some(status) = status {
                let _ = self.sockets.get_mut::<udp::Socket>(self.transfer_socket).send_slice(&status, metadata.endpoint);
            }
        }
    }
}

/// Copies the next datagram of console input into `input` and returns its length, or
/// `None` once nothing is waiting. Lets everything else on the network happen meanwhile.
pub fn receive(input: &mut [u8; MAX_INPUT_BYTES]) -> Option<usize> {
    let network = network()?;
    if board::microseconds().wrapping_sub(network.last_link_check) > LINK_CHECK_MICROSECONDS {
        network.last_link_check = board::microseconds();
        network.choose_carrier();
    }
    network.poll();
    if network.page_input_length > 0 {
        let length = network.page_input_length;
        input[..length].copy_from_slice(&network.page_input[..length]);
        network.page_input_length = 0;
        return Some(length);
    }
    let socket = network.sockets.get_mut::<udp::Socket>(network.input_socket);
    let received = socket.recv_slice(input).ok();
    // Sends anything answered above.
    network.poll();
    let (length, metadata) = received?;
    network.input = network.input.wrapping_add(1);
    // Only IPv4 is on, and only the address decides where output goes.
    let IpAddress::Ipv4(address) = metadata.endpoint.addr;
    if network.listener.heard_from(Host { mac: BROADCAST_MAC, address: address.octets() }) {
        network.new_listener = true;
    }
    Some(length)
}

/// Whether a transfer is arriving, during which the network should get the attention.
pub fn transfer_active() -> bool {
    network().is_some_and(|network| {
        network.transfer.state() == transfer::State::Receiving && board::microseconds().wrapping_sub(network.transfer_heard) < TRANSFER_STALL_MICROSECONDS
    })
}
