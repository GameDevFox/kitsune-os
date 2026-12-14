//! A hub's ports: each started at boot, and all of them looked at again now and then
//! after it: something plugged in since, or a game controller switched on since, which a
//! switched-off Xbox controller needs, as it fails Address Device until its button turns
//! it on, or something unplugged, and maybe plugged in again.
//!
//! A port is started again when its hub says its connection changed, which a reset clears.
//! A device that was there first is forgotten: its listeners dropped and its slot given
//! back, so unplugging something and plugging it in again works, as the user does when a
//! controller won't wake, as on Windows. A hub's own devices aren't forgotten with it.
//! A device that's connected but didn't answer is also tried again by itself, every
//! `RETRY_EVERY_LOOKS` looks, `RETRIES` times, as an Xbox controller switched on during boot
//! sometimes doesn't answer at first and then never changes, which the user saw
//! 2026-12-08. A failed try gives its slot back, but keeps the memory it took, as
//! nothing in USB's memory is ever given back, so the retries are few.

use super::describe::{describe, print_failure, Place};
use super::hid::{self, Input, Listeners};
use super::hub;
use super::rings::Running;
use super::slots::{Attachment, Device, HIGH_SPEED};

/// The hub descriptor's characteristics keep the translator's think time in bits 6 and 5.
const THINK_TIME_SHIFT: u16 = 5;
const THINK_TIME_MASK: u16 = 0x3;
/// How many times a connected device that doesn't answer is tried again by itself, and how
/// many looks apart: 5 tries 2 s apart, each about 10 KB of memory that stays taken.
const RETRIES: u8 = 5;
const RETRY_EVERY_LOOKS: u32 = 2;
/// Ports a hub may have, which `Watched::watching`'s bits hold, port 0 unused.
const MOST_PORTS: usize = 16;

/// Configures a hub, tells the controller it's one, powers its ports, and describes what's
/// on each, resetting the ones with something connected first. The first hub found is kept
/// in `watched`, with the slot of what was addressed on each port, to look at them later.
pub(super) fn describe_hub(running: &mut Running, mut hub_device: Device, multiple_translators: bool, place: Place, listeners: &mut Listeners, watched: &mut Option<Watched>) {
    let device = &mut hub_device;
    match running.select_configuration(device) {
        Ok(value) => println!("USB: {place}'s hub: configuration {value} selected."),
        Err(error) => return print_failure(place, "hub not configured", &error),
    }
    let hub = match hub::descriptor(running, device) {
        Ok(hub) => hub,
        Err(error) => return print_failure(place, "no hub descriptor", &error),
    };
    println!(
        "USB: {place}'s hub: {} ports, characteristics {:#06x}, power good {} ms after it's switched on.",
        hub.ports, hub.characteristics, hub.power_good_milliseconds
    );
    let think_time = u32::from(hub.characteristics >> THINK_TIME_SHIFT & THINK_TIME_MASK);
    if let Err(error) = running.make_hub(device, hub.ports, think_time, multiple_translators) {
        return print_failure(place, "not made a hub", &error);
    }
    if let Err(error) = hub::power_ports(running, device, &hub) {
        return print_failure(place, "hub ports not powered", &error);
    }
    let mut devices = [None; MOST_PORTS];
    let mut retries = [0; MOST_PORTS];
    for hub_port in 1..=hub.ports {
        match start_hub_port(running, device, place.port, hub_port, listeners, watched) {
            Started::Addressed(slot) => devices[usize::from(hub_port)] = Some(slot),
            Started::Not => {}
            Started::Unanswered => retries[usize::from(hub_port)] = RETRIES,
            Started::HubFailed => return,
        }
    }
    if watched.is_none() {
        let watching = ((1u32 << (hub.ports + 1)) - 2) as u16;
        *watched = Some(Watched { hub: hub_device, root_port: place.port, ports: hub.ports, watching, devices, retries, looks: 0 });
    }
}

/// What became of a hub port that `start_hub_port` looked at.
enum Started {
    /// Something there was given an address, and this slot.
    Addressed(u8),
    /// Nothing there.
    Not,
    /// Something connected that didn't answer.
    Unanswered,
    /// The hub itself didn't answer.
    HubFailed,
}

/// Looks at port `hub_port` of `hub`, on root port `root_port`, and if something is
/// connected, resets it and describes it.
fn start_hub_port(running: &mut Running, hub: &mut Device, root_port: u8, hub_port: u8, listeners: &mut Listeners, watched: &mut Option<Watched>) -> Started {
    let child = Place { port: root_port, hub_port: Some(hub_port) };
    let status = match hub::port_status(running, hub, hub_port) {
        Ok(status) => status,
        Err(error) => {
            print_failure(child, "no status", &error);
            return Started::HubFailed;
        }
    };
    let power = if status.powered() { "powered" } else { "unpowered" };
    if !status.connected() {
        println!("USB: {child}: {power}, nothing connected.");
        return Started::Not;
    }
    let after = match hub::reset_port(running, hub, hub_port) {
        Ok((after, true)) if after.enabled() => after,
        Ok((after, _)) => {
            println!("USB: {child}: something connected, but not enabled by a reset: {:#06x}.", after.status);
            return Started::Unanswered;
        }
        Err(error) => {
            print_failure(child, "not reset", &error);
            return Started::HubFailed;
        }
    };
    println!("USB: {child}: {power}, something connected; reset, enabled at {}.", after.speed());
    let speed = after.speed_id();
    let translator = (speed != HIGH_SPEED).then_some((hub.slot, hub_port));
    let attachment = Attachment { root_port, speed, route: u32::from(hub_port), translator };
    match describe(running, &attachment, child, listeners, watched) {
        Some(slot) => Started::Addressed(slot),
        None => Started::Unanswered,
    }
}

pub struct Watched {
    hub: Device,
    root_port: u8,
    ports: u8,
    /// A bit for each port being looked at: all but those whose status couldn't be read.
    watching: u16,
    /// For each port, the slot of the device addressed there, if any.
    devices: [Option<u8>; MOST_PORTS],
    /// For each port, how many more times to try what's connected there but not answering.
    retries: [u8; MOST_PORTS],
    /// How many times the ports have been looked at, to retry every few.
    looks: u32,
}

impl Watched {
    /// Looks at each port: forgets what's gone, starts what's newly connected, and now and
    /// then tries again what's connected without answering.
    pub fn check(&mut self, running: &mut Running, listeners: &mut Listeners, input: &mut impl FnMut(Input)) {
        self.looks = self.looks.wrapping_add(1);
        let retrying = self.looks.is_multiple_of(RETRY_EVERY_LOOKS);
        for port in 1..=self.ports {
            if self.watching & 1 << port == 0 {
                continue;
            }
            let place = Place { port: self.root_port, hub_port: Some(port) };
            let status = match hub::port_status(running, &mut self.hub, port) {
                Ok(status) => status,
                Err(error) => {
                    print_failure(place, "no longer watched, as its status wasn't read", &error);
                    self.watching &= !(1 << port);
                    continue;
                }
            };
            let index = usize::from(port);
            if status.connection_changed() {
                if let Some(slot) = self.devices[index].take() {
                    forget(running, listeners, place, slot);
                    input(Input::Unplugged);
                }
            }
            let left = &mut self.retries[index];
            if !status.connection_changed() {
                if !(retrying && status.connected() && *left > 0 && self.devices[index].is_none()) {
                    continue;
                }
                *left -= 1;
                println!("USB: {place}: connected but not answering, so trying again; {left} more after this.");
            } else if !status.connected() {
                println!("USB: {place}: disconnected.");
                if let Err(error) = hub::clear_connection_change(running, &mut self.hub, port) {
                    print_failure(place, "its change wasn't cleared", &error);
                }
                *left = 0;
                continue;
            } else {
                println!("USB: {place}: something connected or switched on, so starting it.");
                *left = RETRIES;
            }
            // A hub plugged in here isn't watched in turn.
            match start_hub_port(running, &mut self.hub, self.root_port, port, listeners, &mut None) {
                Started::Addressed(slot) => {
                    self.devices[index] = Some(slot);
                    self.retries[index] = 0;
                }
                Started::Not => self.retries[index] = 0,
                Started::Unanswered | Started::HubFailed => {}
            }
        }
    }
}

/// Drops what's listening to the device in `slot`, which has gone from `place`, and gives
/// its slot back.
fn forget(running: &mut Running, listeners: &mut Listeners, place: Place, slot: u8) {
    let endpoints = hid::forget(listeners, slot);
    match running.disable_slot(slot) {
        Ok(()) => println!("USB: {place}: what was in slot {slot} has gone, so its {endpoints} endpoint(s) were forgotten and the slot given back."),
        Err(error) => print_failure(place, "gone, but its slot wasn't given back", &error),
    }
}
