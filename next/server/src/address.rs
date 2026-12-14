//! Where other machines can reach this one, for telling the user where the page is.
//! The user is usually on another machine, so `localhost` would be no use to them.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

/// Any address off this network will do. Connecting a UDP socket sends nothing: it only
/// makes the kernel choose the interface it would route through, whose address is the
/// LAN one. This is TEST-NET-1, reserved for documentation, so it's never a real host.
const ROUTE_PROBE: (Ipv4Addr, u16) = (Ipv4Addr::new(192, 0, 2, 1), 80);
const HOSTNAME_FILE: &str = "/proc/sys/kernel/hostname";

/// This machine's address on the LAN, or `None` without a route off it.
pub fn lan_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(ROUTE_PROBE).ok()?;
    let address = socket.local_addr().ok()?.ip();
    (!address.is_unspecified()).then_some(address)
}

pub fn hostname() -> Option<String> {
    let name = std::fs::read_to_string(HOSTNAME_FILE).ok()?;
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The page's addresses, the most reliable first: the IP, then the name, which only
/// works where the LAN resolves it.
pub fn page_urls(port: u16) -> Vec<String> {
    let hosts = [lan_address().map(|address| address.to_string()), hostname()];
    let urls: Vec<String> = hosts.into_iter().flatten().map(|host| format!("http://{host}:{port}/")).collect();
    if urls.is_empty() {
        vec![format!("http://localhost:{port}/")]
    } else {
        urls
    }
}
