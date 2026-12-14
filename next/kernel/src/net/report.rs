//! What the network says about itself: news since the main loop last asked, and the
//! state of everything for the `c` checks.

use network::frame::Ipv4Address;
use network::phy::{Link, Speed};
use network::transfer;

use super::{network, Lease};

/// Prints a lease got, a new host the console's output goes to, and a transfer finished,
/// since this was last called. Call it where printing is safe, such as the main loop, as
/// all happen in the middle of reading input.
pub fn report() {
    let Some(network) = network() else { return };
    let lease = network.news.take();
    let carried = core::mem::take(&mut network.carried_news).then_some(network.device.carrier);
    let name = network.device.carrier.name();
    let lost = core::mem::take(&mut network.held_lost);
    let listener = core::mem::take(&mut network.new_listener).then(|| network.listener.host()).flatten();
    let finished = core::mem::take(&mut network.transfer_finished).then(|| {
        let elapsed = network.transfer_heard.wrapping_sub(network.transfer_started).max(1);
        (network.transfer.state(), network.transfer.size(), elapsed)
    });
    if let Some(carrier) = carried {
        println!("Network: now over {}, asking for an address.", carrier.name());
    }
    if let Some(lease) = lease {
        println!("{name}: {}.", Leased(lease));
    }
    if lost > 0 {
        println!("Ethernet: {lost} bytes of output from before there was an address didn't fit, and weren't sent.");
    }
    if let Some(host) = listener {
        println!("Ethernet: console output now goes only to {}.", Address(host.address));
    }
    if let Some((state, size, elapsed)) = finished {
        let checked = if state == transfer::State::Complete { "and its checksum is right" } else { "but its checksum is wrong" };
        // Bytes per microsecond are megabytes per second.
        let (whole, tenths) = (size / elapsed, size * 10 / elapsed % 10);
        println!("Transfer: {size} bytes arrived in {} ms, {whole}.{tenths} MB/s, {checked}.", elapsed / 1000);
    }
}

struct Address(Ipv4Address);

impl core::fmt::Display for Address {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        let [a, b, c, d] = self.0;
        write!(formatter, "{a}.{b}.{c}.{d}")
    }
}

/// A lease, as words.
struct Leased(Lease);

impl core::fmt::Display for Leased {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        let lease = self.0;
        write!(formatter, "address {} from {}", lease.address, lease.server)?;
        if let Some(router) = lease.router {
            write!(formatter, ", router {router}")?;
        }
        Ok(())
    }
}

/// A link, as words.
pub(super) struct Described(pub(super) Link);

impl core::fmt::Display for Described {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        let speed = match self.0.speed {
            Speed::Mbps10 => 10,
            Speed::Mbps100 => 100,
            Speed::Mbps1000 => 1000,
        };
        let duplex = if self.0.full_duplex { "full" } else { "half" };
        write!(formatter, "link at {speed} Mbit/s {duplex} duplex")
    }
}

/// Prints the controller's state and what it has received, for the `c` checks.
pub fn check() {
    let Some(network) = network() else {
        println!("Ethernet: off.");
        return;
    };
    // Gathered first, as printing writes to the network too.
    let [a, b, c, d, e, f] = network.cable_mac;
    let (phy_id, link) = (network.device.ethernet.phy_id(), network.device.ethernet.poll_link());
    let (frames, input, damaged, served) = (network.device.frames, network.input, network.device.damaged, network.web.served);
    let (lease, listener) = (network.lease, network.listener.host());
    print!("Ethernet: {a:02x}:{b:02x}:{c:02x}:{d:02x}:{e:02x}:{f:02x}, ");
    match phy_id {
        Ok(id) => print!("PHY {id:#010x}, "),
        Err(error) => print!("no answer from the PHY: {error:?}, "),
    }
    match link {
        Ok(Some(link)) => print!("{}, ", Described(link)),
        Ok(None) => print!("no link, "),
        Err(error) => print!("link unknown: {error:?}, "),
    }
    match lease {
        Some(lease) => print!("{}, ", Leased(lease)),
        None => print!("no address yet, "),
    }
    match listener {
        Some(host) => print!("console to {}, ", Address(host.address)),
        None => print!("console to everyone, "),
    }
    println!("{frames} frames received, {input} of them console input, {damaged} damaged, {served} web request(s) answered.");
    let carrier = network.device.carrier;
    let radio = crate::wifi::running().map(|radio| (radio.sent, radio.received, radio.failures));
    match radio {
        Some((sent, received, failures)) => println!("Network: over {}; Wi-Fi has sent {sent} frames and received {received}, with {failures} failures.", carrier.name()),
        None => println!("Network: over {}; Wi-Fi isn't running.", carrier.name()),
    }
}
