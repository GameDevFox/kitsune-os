//! The Wi-Fi chip, a Cypress CYW43455, on the Pi's second SD controller over SDIO, as the
//! first step of Wi-Fi in `NEXT.md`: powering it, bringing it up, loading its firmware, and
//! scanning and joining, from the Wi-Fi screen, or the checks, which print every step. Once
//! started, it's kept, in `radio`.

use broadcom::link::Link;
use broadcom::{backplane, cores};
use sdio::cis::{self, REVISION};
use sdio::extended::{set_block_size, use_four_bits};

use crate::board::sdio::{Controller, DEFAULT_SPEED_HZ};
use crate::board;
use radio::MOST_NAME_BYTES;

mod firmware;
mod radio;
mod scan;
mod starting;
mod talk;

pub use radio::{radio, running, save, saved, Radio, State};
pub use scan::MOST_NETWORKS;

/// The firmware's EMMC clock, this controller's base clock, by its id.
const EMMC_CLOCK: u32 = 1;
const COMMON: u32 = 0;
/// The function whose registers are the window onto the chip's backplane.
const BACKPLANE: u32 = 1;
/// ChipCommon's word with the address of the enumeration ROM, which lists the chip's cores.
const ROM_POINTER: u32 = 0xfc;
const WORD_BYTES: usize = 4;
const MAC_BYTES: usize = 6;
const MICROSECONDS_PER_MILLISECOND: u32 = 1000;

/// Starts the chip afresh, scans, and joins the network saved on the card, printing each
/// step, and keeps it running. The radio's only borrowed for each step, not while printing,
/// as printing goes out over the network, which may be the radio's.
pub fn check() {
    radio::forget();
    starting::cancel();
    let Some(radio) = start() else { return };
    radio::keep(radio);
    let start = board::microseconds();
    let Some(scanned) = running().map(Radio::scan) else { return };
    match scanned {
        Ok(networks) => {
            let count = networks.found.iter().flatten().count();
            let took = board::microseconds().wrapping_sub(start) / MICROSECONDS_PER_MILLISECOND;
            println!("Wi-Fi: {count} networks in {took} ms{}:", if networks.finished { "" } else { ", before the scan ran out of time" });
            for network in networks.found.iter().flatten() {
                let name = core::str::from_utf8(network.ssid()).unwrap_or("(not text)");
                println!("Wi-Fi:   {:>4} dBm, channel {:>2}, {:?}, {name:?}", network.signal, network.channel, network.security);
            }
        }
        Err(failure) => println!("Wi-Fi: the scan failed: {failure}."),
    }
    let network = match saved() {
        Ok(Some(network)) => network,
        Ok(None) => return println!("Wi-Fi: no network saved, so none joined."),
        Err(()) => return println!("Wi-Fi: the saved network's file isn't one."),
    };
    let start = board::microseconds();
    let Some(joined) = running().map(|radio| radio.join(network.ssid(), network.passphrase())) else { return };
    let took = board::microseconds().wrapping_sub(start) / MICROSECONDS_PER_MILLISECOND;
    match joined {
        Ok(()) => println!("Wi-Fi: joined the saved network, in {took} ms."),
        Err(failure) => println!("Wi-Fi: joining the saved network failed, in {took} ms: {failure:?}."),
    }
}

/// Starts the chip, or finishes starting it, taking every step at once, which takes about a
/// second: for the checks and the Wi-Fi screen. `None` if it won't start.
fn start() -> Option<Radio> {
    if !starting::begin(false) {
        return None;
    }
    loop {
        if let Some(done) = starting::step() {
            return done.map(|(radio, _)| radio);
        }
    }
}

/// Once the chip's powered, brings it up over SDIO, says who it is, and finds the cores the
/// firmware needs, printing each step: `None` if any fails.
fn bring_up(base: usize, was_on: Option<bool>) -> Option<(Controller, broadcom::firmware::Chip)> {
    let Some(base_hz) = board::clock_rates(EMMC_CLOCK).0.filter(|&hz| hz > 0) else {
        println!("Wi-Fi: the firmware gave no rate for the EMMC clock.");
        return None;
    };
    let mut controller = Controller::new(base);
    let rate = match controller.set_up(base_hz) {
        Ok(rate) => rate,
        Err(error) => return failed(format_args!("the SD controller didn't start: {error:?}")),
    };
    println!("Wi-Fi: power was {}, and is on; SD clock {rate} Hz, from {base_hz} Hz.", match was_on {
        Some(true) => "on",
        Some(false) => "off",
        None => "unknown",
    });
    let card = match sdio::bring_up(&mut controller) {
        Ok(card) => card,
        Err(error) => return failed(format_args!("the chip didn't come up over SDIO: {error:?}")),
    };
    let revision = sdio::read_byte(&mut controller, COMMON, REVISION);
    match (revision, cis::identity(&mut controller)) {
        (Ok(revision), Ok(Some(identity))) => println!(
            "Wi-Fi: the chip's up, at address {:#06x}, with {} functions, CCCR revision {revision:#04x}, made by {:#06x}, card {:#06x}.",
            card.rca, card.functions, identity.manufacturer, identity.card
        ),
        (revision, identity) => println!("Wi-Fi: the chip's up, at address {:#06x}, but reading it gave {revision:?} and {identity:?}.", card.rca),
    }
    match controller.set_clock(base_hz, DEFAULT_SPEED_HZ) {
        Ok(rate) => println!("Wi-Fi: SD clock now {rate} Hz."),
        Err(error) => return failed(format_args!("the faster clock didn't start: {error:?}")),
    }
    match sdio::enable_function(&mut controller, BACKPLANE).and_then(|()| backplane::chip(&mut controller)) {
        Ok(chip) => println!("Wi-Fi: the chip says it's the {:x}, revision {}, package {}.", chip.id, chip.revision, chip.package),
        Err(error) => return failed(format_args!("couldn't read the chip's ID from its backplane: {error:?}")),
    }
    match find_cores(&mut controller) {
        Ok(Some(chip)) => Some((controller, chip)),
        Ok(None) => None,
        Err(error) => failed(format_args!("a block transfer failed: {error:?}")),
    }
}

/// Says why the chip didn't start.
fn failed<T>(why: core::fmt::Arguments) -> Option<T> {
    println!("Wi-Fi: {why}.");
    None
}

/// Reads by CMD53 what CMD52 read, then the enumeration ROM, on 1 data line and then on 4,
/// which must agree, and finds the cores the firmware needs there: `None` if it lacks one.
fn find_cores(controller: &mut Controller) -> Result<Option<broadcom::firmware::Chip>, sdio::Error> {
    set_block_size(controller, BACKPLANE, backplane::BLOCK_BYTES)?;
    let mut word = [0; WORD_BYTES];
    backplane::read(controller, backplane::CHIP_COMMON, &mut word)?;
    let chip = backplane::Chip::from_word(u32::from_le_bytes(word));
    backplane::read(controller, backplane::CHIP_COMMON + ROM_POINTER, &mut word)?;
    let rom = u32::from_le_bytes(word);
    let mut narrow = [0; cores::ROM_BYTES];
    backplane::read(controller, rom, &mut narrow)?;
    use_four_bits(controller)?;
    controller.use_four_bits();
    let mut wide = [0; cores::ROM_BYTES];
    backplane::read(controller, rom, &mut wide)?;
    let first = u32::from_le_bytes([wide[0], wide[1], wide[2], wide[3]]);
    println!(
        "Wi-Fi: by CMD53, the chip's the {:x}; its ROM at {rom:#x} starts {first:#010x}, and reads {} on 4 data lines as on 1.",
        chip.id,
        if narrow == wide { "the same" } else { "DIFFERENTLY" }
    );
    let at = |core, wrapper| cores::find(&wide, core, wrapper).map_or(0, |region| region.address);
    println!(
        "Wi-Fi: {} regions; the ARM's registers at {:#x}, its wrapper at {:#x}, the radio's wrapper at {:#x}, the SDIO core at {:#x}.",
        cores::regions(&wide).count(),
        at(cores::ARM_CR4, false),
        at(cores::ARM_CR4, true),
        at(cores::RADIO, true),
        at(cores::SDIO, false)
    );
    let Some(chip) = broadcom::firmware::Chip::find(&wide) else {
        println!("Wi-Fi: the ROM lacks a core the firmware needs.");
        return Ok(None);
    };
    Ok(Some(chip))
}

/// With the firmware running, loads the regulatory data, asks who it is, and brings the
/// radio up, returning the way to talk to it and the chip's MAC address: `None` if it
/// didn't answer.
fn talk_up(controller: &mut Controller, chip: &broadcom::firmware::Chip) -> Option<(Link, [u8; MAC_BYTES])> {
    let mut link = Link::new(chip.sdio_core);
    let mac = match talk::hello(controller, &mut link) {
        Ok(hello) => {
            let [a, b, c, d, e, f] = hello.mac;
            println!("Wi-Fi: regulatory data loaded, status {}; MAC address {a:02x}:{b:02x}:{c:02x}:{d:02x}:{e:02x}:{f:02x}.", hello.regulatory);
            println!("Wi-Fi: the firmware says it's {}.", hello.version());
            println!("Wi-Fi: it can do {}.", hello.capabilities());
            hello.mac
        }
        Err(failure) => return failed(format_args!("the firmware didn't answer: {failure}")),
    };
    if let Err(failure) = scan::up(controller, &mut link) {
        return failed(format_args!("the radio didn't come up: {failure}"));
    }
    Some((link, mac))
}

/// Starts the chip, if a network's saved on the card, to join it; the main loop's `poll`
/// sees both through, in about 5 s, while everything else carries on. For boot.
pub fn join_saved() {
    match saved() {
        Ok(Some(_)) => {
            starting::begin(true);
        }
        Ok(None) => {}
        Err(()) => println!("Wi-Fi: the saved network's file isn't one, so none joined."),
    }
}

/// Starts joining the saved network, the chip being running.
fn begin_saved_join() {
    let Ok(Some(network)) = saved() else { return };
    let name = core::str::from_utf8(network.ssid()).unwrap_or("(not text)");
    match running().map(|radio| radio.begin_join(network.ssid(), network.passphrase())) {
        Some(Ok(())) => println!("Wi-Fi: joining {name}, the saved network."),
        Some(Err(failure)) => println!("Wi-Fi: joining {name} failed at once: {failure:?}."),
        None => {}
    }
}

/// Whether Wi-Fi's on its way to a network, or on one: starting the chip to join one,
/// joining, or joined.
pub fn connecting() -> bool {
    starting::underway() == Some(true) || running().is_some_and(|radio| matches!(radio.state(), State::Joining { .. } | State::Joined))
}

/// Takes the chip's start a step on, and sees a join through, without waiting, saying when
/// either's over. For the main loop.
pub fn poll() {
    let pass = board::microseconds();
    let stepped = starting::step();
    let longest = starting::note_pass(board::microseconds().wrapping_sub(pass));
    if let Some(done) = stepped {
        println!("Wi-Fi: started in the background, its longest pass taking {} ms.", longest / MICROSECONDS_PER_MILLISECOND);
        if let Some((radio, then_join)) = done {
            radio::keep(radio);
            if then_join {
                begin_saved_join();
            }
        }
        return;
    }
    let Some((state, took, name, length)) = running().and_then(|radio| {
        let (state, took) = radio.poll()?;
        let mut name = [0; MOST_NAME_BYTES];
        name[..radio.name().len()].copy_from_slice(radio.name());
        Some((state, took, name, radio.name().len()))
    }) else {
        return;
    };
    let name = core::str::from_utf8(&name[..length]).unwrap_or("(not text)");
    match state {
        radio::State::Joined => println!("Wi-Fi: joined {name}, in {took} ms."),
        radio::State::Failed(failure) => println!("Wi-Fi: joining {name} failed, in {took} ms: {failure:?}."),
        radio::State::Idle | radio::State::Joining { .. } => {}
    }
}
