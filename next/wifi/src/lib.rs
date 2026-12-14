//! The Wi-Fi settings' own logic, apart from the chip: the networks listed, the passphrase
//! typed, and the network remembered on the card. `docs/vision.md`, "Wi-Fi settings", is the design.
#![cfg_attr(not(test), no_std)]

pub mod entry;
pub mod list;
pub mod saved;
