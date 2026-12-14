//! Getting an IPv4 address by DHCP (RFC 2131), as simply as works with a home router.
//!
//! The client broadcasts a discover, the router offers an address, the client broadcasts
//! a request for it, and the router acknowledges. Every message asks the router to
//! broadcast its reply, so the client never has to receive at an address it doesn't have
//! yet. Halfway through the lease it asks for the same address again, the same way, and
//! starts over from a discover if that fails. It doesn't check whether the address is in
//! use, as RFC 2131 suggests, or use every option a router may send.
//!
//! This only decides what to send and when, and reads what comes back. The kernel sends
//! and receives the datagrams, and passes the time in, so it can be tested here.

use crate::frame::{Ipv4Address, MacAddress};

pub const CLIENT_PORT: u16 = 68;
pub const SERVER_PORT: u16 = 67;

// The fixed part of a message, inherited from BOOTP.
const OPERATION: usize = 0;
const HARDWARE_TYPE: usize = 1;
const HARDWARE_LENGTH: usize = 2;
const TRANSACTION: usize = 4;
const FLAGS: usize = 10;
const YOUR_ADDRESS: usize = 16;
const CLIENT_HARDWARE_ADDRESS: usize = 28;
const MAGIC_COOKIE: usize = 236;
const OPTIONS: usize = 240;
const REQUEST: u8 = 1;
const REPLY: u8 = 2;
const ETHERNET: u8 = 1;
const MAC_BYTES: u8 = 6;
/// Asks the server to broadcast its reply, as the client has no address to receive at.
const BROADCAST_FLAG: u16 = 0x8000;
/// Marks the rest as DHCP options rather than BOOTP's vendor area.
const COOKIE: [u8; 4] = [0x63, 0x82, 0x53, 0x63];
/// Some servers ignore messages shorter than BOOTP's, so they're padded to it.
pub const MESSAGE_BYTES: usize = 300;

// Options are a code, a length, then that many bytes, except these two.
const OPTION_PAD: u8 = 0;
const OPTION_END: u8 = 255;
const OPTION_SUBNET_MASK: u8 = 1;
const OPTION_ROUTER: u8 = 3;
/// The name the router shows for this client in its list.
const OPTION_HOST_NAME: u8 = 12;
const OPTION_REQUESTED_ADDRESS: u8 = 50;
const OPTION_LEASE_TIME: u8 = 51;
const OPTION_MESSAGE_TYPE: u8 = 53;
const OPTION_SERVER: u8 = 54;
const OPTION_PARAMETER_REQUEST_LIST: u8 = 55;

const DISCOVER: u8 = 1;
const OFFER: u8 = 2;
const DHCP_REQUEST: u8 = 3;
const ACKNOWLEDGE: u8 = 5;
const REFUSE: u8 = 6;

pub const HOST_NAME: &[u8] = b"kitsune";

/// How long to wait for a reply before asking again.
pub const RETRY_MICROSECONDS: u64 = 4_000_000;
/// How many times a request is sent before starting over with a discover.
const REQUEST_ATTEMPTS: u32 = 3;
/// For a router that leaves the lease time out, which RFC 2131 doesn't allow.
const DEFAULT_LEASE_SECONDS: u32 = 3600;
const MICROSECONDS_PER_SECOND: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Offer,
    Acknowledge,
    /// The server won't give the address asked for.
    Refuse,
}

/// What a server's reply says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reply {
    pub kind: Kind,
    pub address: Ipv4Address,
    pub server: Option<Ipv4Address>,
    pub lease_seconds: Option<u32>,
    pub subnet_mask: Option<Ipv4Address>,
    pub router: Option<Ipv4Address>,
}

/// Writes the fixed part of a request from `mac` into `out`, and returns where the options
/// start.
fn start_message(mac: MacAddress, transaction: u32, out: &mut [u8]) -> usize {
    let out = &mut out[..MESSAGE_BYTES];
    out.fill(0);
    out[OPERATION] = REQUEST;
    out[HARDWARE_TYPE] = ETHERNET;
    out[HARDWARE_LENGTH] = MAC_BYTES;
    out[TRANSACTION..TRANSACTION + 4].copy_from_slice(&transaction.to_be_bytes());
    out[FLAGS..FLAGS + 2].copy_from_slice(&BROADCAST_FLAG.to_be_bytes());
    out[CLIENT_HARDWARE_ADDRESS..CLIENT_HARDWARE_ADDRESS + 6].copy_from_slice(&mac);
    out[MAGIC_COOKIE..OPTIONS].copy_from_slice(&COOKIE);
    OPTIONS
}

/// Appends one option at `at`, and returns where the next goes.
fn put_option(out: &mut [u8], at: usize, code: u8, value: &[u8]) -> usize {
    out[at] = code;
    out[at + 1] = value.len() as u8;
    out[at + 2..at + 2 + value.len()].copy_from_slice(value);
    at + 2 + value.len()
}

/// The options both messages end with: the client's name, what it wants to hear about,
/// and the end.
fn finish_message(out: &mut [u8], at: usize) -> usize {
    let at = put_option(out, at, OPTION_HOST_NAME, HOST_NAME);
    let at = put_option(out, at, OPTION_PARAMETER_REQUEST_LIST, &[OPTION_SUBNET_MASK, OPTION_ROUTER, OPTION_LEASE_TIME]);
    out[at] = OPTION_END;
    MESSAGE_BYTES
}

/// Builds a discover into `out`, which must hold `MESSAGE_BYTES`, and returns its length.
pub fn discover(mac: MacAddress, transaction: u32, out: &mut [u8]) -> usize {
    let at = start_message(mac, transaction, out);
    let at = put_option(out, at, OPTION_MESSAGE_TYPE, &[DISCOVER]);
    finish_message(out, at)
}

/// Builds a request for `address` from `server` into `out`, which must hold
/// `MESSAGE_BYTES`, and returns its length.
pub fn request(mac: MacAddress, transaction: u32, address: Ipv4Address, server: Ipv4Address, out: &mut [u8]) -> usize {
    let at = start_message(mac, transaction, out);
    let at = put_option(out, at, OPTION_MESSAGE_TYPE, &[DHCP_REQUEST]);
    let at = put_option(out, at, OPTION_REQUESTED_ADDRESS, &address);
    let at = put_option(out, at, OPTION_SERVER, &server);
    finish_message(out, at)
}

fn address_in(value: &[u8]) -> Option<Ipv4Address> {
    value.get(..4)?.try_into().ok()
}

/// Reads a server's reply to `mac` in `transaction`, or `None` if `message` isn't one: a
/// message to another client, or for an earlier exchange, is ignored.
pub fn parse(message: &[u8], mac: MacAddress, transaction: u32) -> Option<Reply> {
    let fixed = message.get(..OPTIONS)?;
    let ours = fixed[OPERATION] == REPLY
        && fixed[HARDWARE_TYPE] == ETHERNET
        && fixed[HARDWARE_LENGTH] == MAC_BYTES
        && fixed[TRANSACTION..TRANSACTION + 4] == transaction.to_be_bytes()
        && fixed[CLIENT_HARDWARE_ADDRESS..CLIENT_HARDWARE_ADDRESS + 6] == mac
        && fixed[MAGIC_COOKIE..OPTIONS] == COOKIE;
    if !ours {
        return None;
    }
    let mut kind = None;
    let mut reply = Reply {
        kind: Kind::Offer,
        address: address_in(&fixed[YOUR_ADDRESS..])?,
        server: None,
        lease_seconds: None,
        subnet_mask: None,
        router: None,
    };
    let mut options = &message[OPTIONS..];
    loop {
        match *options {
            [] | [OPTION_END, ..] => break,
            [OPTION_PAD, ref rest @ ..] => options = rest,
            [code, length, ref rest @ ..] => {
                let (value, rest) = rest.split_at_checked(usize::from(length))?;
                match code {
                    OPTION_MESSAGE_TYPE => {
                        kind = match value {
                            [OFFER] => Some(Kind::Offer),
                            [ACKNOWLEDGE] => Some(Kind::Acknowledge),
                            [REFUSE] => Some(Kind::Refuse),
                            _ => None,
                        }
                    }
                    OPTION_SERVER => reply.server = address_in(value),
                    OPTION_LEASE_TIME => reply.lease_seconds = Some(u32::from_be_bytes(value.try_into().ok()?)),
                    OPTION_SUBNET_MASK => reply.subnet_mask = address_in(value),
                    // The first router listed is the one to use.
                    OPTION_ROUTER => reply.router = address_in(value),
                    _ => {}
                }
                options = rest;
            }
            // A code with no room for its length.
            [_] => return None,
        }
    }
    reply.kind = kind?;
    Some(reply)
}

/// An address the client holds, from `acquired`, in the caller's microseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lease {
    pub address: Ipv4Address,
    pub server: Ipv4Address,
    pub lease_seconds: u32,
    pub subnet_mask: Option<Ipv4Address>,
    pub router: Option<Ipv4Address>,
    pub acquired: u64,
}

impl Lease {
    /// When to ask for it again: halfway through, as RFC 2131's renewal time defaults to.
    fn renew_at(&self) -> u64 {
        self.acquired + u64::from(self.lease_seconds) * MICROSECONDS_PER_SECOND / 2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Discovering,
    Requesting { address: Ipv4Address, server: Ipv4Address, attempts: u32 },
    Bound,
}

/// Gets an address and keeps it. Call `poll` often, and send what it builds, and pass
/// every datagram that arrives for `CLIENT_PORT` to `receive`.
pub struct Client {
    mac: MacAddress,
    transaction: u32,
    state: State,
    /// When the last message went, or `None` if the next is due at once.
    sent: Option<u64>,
    lease: Option<Lease>,
}

impl Client {
    /// `transaction` should differ from boot to boot, so that replies to an earlier
    /// boot's messages aren't taken for replies to these.
    pub fn new(mac: MacAddress, transaction: u32) -> Self {
        Self { mac, transaction, state: State::Discovering, sent: None, lease: None }
    }

    /// The address held, if any. It's kept while asking for it again.
    pub fn lease(&self) -> Option<Lease> {
        self.lease
    }

    /// Builds the message due at `now` into `out`, which must hold `MESSAGE_BYTES`, and
    /// returns its length, or `None` if nothing is due.
    pub fn poll(&mut self, now: u64, out: &mut [u8]) -> Option<usize> {
        let waited = |sent: Option<u64>| sent.is_none_or(|sent| now.saturating_sub(sent) >= RETRY_MICROSECONDS);
        let length = match self.state {
            State::Bound => {
                let lease = self.lease?;
                if now < lease.renew_at() {
                    return None;
                }
                self.next_transaction();
                self.state = State::Requesting { address: lease.address, server: lease.server, attempts: 1 };
                request(self.mac, self.transaction, lease.address, lease.server, out)
            }
            _ if !waited(self.sent) => return None,
            State::Discovering => discover(self.mac, self.transaction, out),
            State::Requesting { attempts, .. } if attempts >= REQUEST_ATTEMPTS => {
                self.start_over();
                discover(self.mac, self.transaction, out)
            }
            State::Requesting { address, server, attempts } => {
                self.state = State::Requesting { address, server, attempts: attempts + 1 };
                request(self.mac, self.transaction, address, server, out)
            }
        };
        self.sent = Some(now);
        Some(length)
    }

    /// Takes a datagram that arrived for `CLIENT_PORT` at `now`, and returns the lease if
    /// this one gave a new one.
    pub fn receive(&mut self, message: &[u8], now: u64) -> Option<Lease> {
        let reply = parse(message, self.mac, self.transaction)?;
        match (self.state, reply.kind) {
            (State::Discovering, Kind::Offer) => {
                // An offer must say which server made it, so the request can name it.
                self.state = State::Requesting { address: reply.address, server: reply.server?, attempts: 0 };
                self.sent = None;
                None
            }
            (State::Requesting { address, server, .. }, Kind::Acknowledge) if reply.address == address => {
                let lease = Lease {
                    address,
                    server,
                    lease_seconds: reply.lease_seconds.unwrap_or(DEFAULT_LEASE_SECONDS),
                    subnet_mask: reply.subnet_mask,
                    router: reply.router,
                    acquired: now,
                };
                self.state = State::Bound;
                self.lease = Some(lease);
                Some(lease)
            }
            (State::Requesting { .. }, Kind::Refuse) => {
                self.start_over();
                None
            }
            _ => None,
        }
    }

    /// Drops any address held, and discovers again in a new exchange.
    fn start_over(&mut self) {
        self.lease = None;
        self.state = State::Discovering;
        self.sent = None;
        self.next_transaction();
    }

    fn next_transaction(&mut self) {
        self.transaction = self.transaction.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests;
