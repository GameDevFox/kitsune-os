//! Which carries the network, one at a time, the simplest first, as the user chose: the cable
//! while it has a link, else Wi-Fi while a network's joined, else the cable again, ready for
//! when it's plugged in. Each has its own MAC address, as the access point only takes frames
//! from the one that joined it, so a change of carrier asks DHCP for an address afresh.

use smoltcp::socket::dhcpv4;
use smoltcp::wire::{EthernetAddress, HardwareAddress};

use network::frame::Ipv4Address;

use super::device::Carrier;
use super::{network, Network};
use crate::{board, wifi};

/// After the controller starts, how long a cable's link may take to come up, about 3 s, and
/// some: until then the network counts as connecting, though no link's seen yet.
const LINK_GRACE_MICROSECONDS: u32 = 5_000_000;

/// How the network stands, as the Title screen says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// With this address.
    Connected(Ipv4Address),
    /// A link's up, or coming, but there's no address yet.
    Connecting,
    /// No cable's link, and no Wi-Fi network joining or joined.
    Offline,
}

pub fn status() -> Status {
    let Some(network) = network() else { return Status::Offline };
    if let Some(address) = network.address() {
        return Status::Connected(address);
    }
    let starting = board::microseconds().wrapping_sub(network.started_at) < LINK_GRACE_MICROSECONDS;
    if starting || network.cable_link || wifi::connecting() { Status::Connecting } else { Status::Offline }
}

impl Carrier {
    /// As the network's lines are headed.
    pub fn name(self) -> &'static str {
        match self {
            Carrier::Cable => "Ethernet",
            Carrier::WiFi => "Wi-Fi",
        }
    }
}

impl Network {
    /// Checks the cable's link and Wi-Fi's, and moves the network to whichever should
    /// carry it, if that's changed. Two MDIO reads, about 50 us.
    pub(super) fn choose_carrier(&mut self) {
        let cable = matches!(self.device.ethernet.poll_link(), Ok(Some(_)));
        self.cable_link = cable;
        let joined = wifi::running().filter(|radio| radio.joined().is_some()).map(|radio| radio.mac());
        let (carrier, mac) = match joined {
            Some(mac) if !cable => (Carrier::WiFi, mac),
            _ => (Carrier::Cable, self.cable_mac),
        };
        if carrier == self.device.carrier {
            return;
        }
        self.device.carrier = carrier;
        self.mac = mac;
        self.interface.set_hardware_addr(HardwareAddress::Ethernet(EthernetAddress(mac)));
        self.sockets.get_mut::<dhcpv4::Socket>(self.dhcp).reset();
        self.set_lease(None);
        self.carried_news = true;
    }
}
