//! Networking that doesn't depend on the hardware: building and reading frames, answering
//! ARP and pings, getting an address by DHCP, reading the standard registers of an
//! Ethernet PHY, the console's format over UDP, which the kernel and server share, and
//! fast transfers into memory, and just enough HTTP and WebSocket to serve a page that stays connected. The board's driver sends and receives the frames.
#![cfg_attr(not(test), no_std)]

pub mod arp;
pub mod bundle;
pub mod console;
pub mod dhcp;
pub mod frame;
pub mod history;
pub mod http;
pub mod icmp;
pub mod phy;
pub mod stack;
pub mod transfer;
pub mod websocket;

