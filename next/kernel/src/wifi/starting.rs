//! Starting the chip as steps the main loop takes, so the second it takes doesn't hold the
//! boot up: powering it off, 10 ms, and on, 150 ms, waited out by the clock rather than by
//! spinning; bringing it up over SDIO; then the firmware, a few pieces each pass, as many as
//! fit in about half a frame; then a check each pass for its fast clock, which comes once
//! it's running, about 100 ms on; then the first words with it. The checks and the Wi-Fi screen,
//! which want it at once, take the steps one after another, in `wifi::start`.

use core::cell::UnsafeCell;

use broadcom::clock;
use broadcom::firmware::{self, Chip};

use super::firmware::Loader;
use super::Radio;
use crate::board::gpio::{Gpio, Pull};
use crate::board::sdio::Controller;
use crate::{board, devices};

/// The firmware's GPIO expander line that powers the chip, `WL_ON` in the device tree.
const WL_ON: u32 = 1;
/// Its SDIO lines, the clock, the command, then 4 of data, as the device tree's `sdio_pins`:
/// Alt3, with pull-ups on all but the clock.
const SDIO_PINS: core::ops::Range<u32> = 34..40;
const SDIO_ALTERNATE: usize = 3;
const CLOCK_PIN: u32 = 34;
/// Off long enough to reset, then on long enough to start: the delays Plan 9's `ether4330`
/// uses.
const OFF_MICROSECONDS: u32 = 10_000;
const ON_MICROSECONDS: u32 = 150_000;
/// How long one pass may spend writing firmware: about half a frame at 60 Hz. A piece takes
/// about 4.5 ms.
const PASS_MICROSECONDS: u32 = 8_000;
/// How long the firmware may take to turn its fast clock on: Plan 9's 5 s. It takes about
/// 100 ms.
const BOOT_MICROSECONDS: u32 = 5_000_000;
const MICROSECONDS_PER_MILLISECOND: u32 = 1000;
const KILOBYTE: u32 = 1024;

enum Stage {
    /// Powered off until this time.
    Off { until: u32 },
    /// Powered on, and given until this time to start.
    On { until: u32 },
    Loading { controller: Controller, chip: Chip, loader: Loader, since: u32 },
    /// The firmware released, until its fast clock comes, by this time at the latest.
    Booting { controller: Controller, chip: Chip, until: u32 },
    /// The fast clock's come, and the first words with the firmware come next.
    Booted { controller: Controller, chip: Chip },
}

pub struct Starting {
    stage: Stage,
    base: usize,
    was_on: Option<bool>,
    /// Whether the saved network's to be joined once it's started.
    pub then_join: bool,
}

struct Shared(UnsafeCell<Option<Starting>>);

// SAFETY: as for `radio::Shared`; nothing reached from printing uses it.
unsafe impl Sync for Shared {}

static STARTING: Shared = Shared(UnsafeCell::new(None));

fn slot() -> &'static mut Option<Starting> {
    // SAFETY: as for `Shared`. Callers don't keep it past their step.
    unsafe { &mut *STARTING.0.get() }
}

/// The longest pass the main loop's spent on a start, in microseconds, to keep an eye on
/// how long one holds it up.
static LONGEST: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Notes that a pass took `microseconds`, returning the longest yet, and forgetting them
/// when no start's under way, as the next is a new one.
pub fn note_pass(microseconds: u32) -> u32 {
    use core::sync::atomic::Ordering::Relaxed;
    let longest = LONGEST.fetch_max(microseconds, Relaxed).max(microseconds);
    if slot().is_none() {
        LONGEST.store(0, Relaxed);
    }
    longest
}

/// Whether the chip's being started, and if so, whether a join's to follow.
pub fn underway() -> Option<bool> {
    slot().as_ref().map(|starting| starting.then_join)
}

/// Gives up any start under way, as before starting afresh.
pub fn cancel() {
    *slot() = None;
}

/// Begins starting the chip, unless it's being started already; `then_join` asks for the
/// saved network to be joined after. Returns whether it's under way.
pub fn begin(then_join: bool) -> bool {
    if let Some(starting) = slot().as_mut() {
        starting.then_join |= then_join;
        return true;
    }
    let (Some(base), Some(gpio)) = (devices::address_of("mmcnr"), devices::address_of("gpio")) else {
        println!("Wi-Fi: no SD controller for it in the device tree, so skipped.");
        return false;
    };
    let gpio = Gpio::new(gpio);
    for pin in SDIO_PINS {
        gpio.set_alternate(pin, SDIO_ALTERNATE);
        gpio.set_pull(pin, if pin == CLOCK_PIN { Pull::None } else { Pull::Up });
    }
    let was_on = board::expander_line(WL_ON);
    if !board::set_expander_line(WL_ON, false) {
        println!("Wi-Fi: the firmware wouldn't switch the chip's power, WL_ON.");
        return false;
    }
    let until = board::microseconds().wrapping_add(OFF_MICROSECONDS);
    *slot() = Some(Starting { stage: Stage::Off { until }, base, was_on, then_join });
    true
}

/// Whether `until` has come.
fn passed(until: u32) -> bool {
    (board::microseconds().wrapping_sub(until) as i32) >= 0
}

/// Takes the next step, if it's time, returning once it's over: with the radio, and whether
/// to join, or `None` if it failed, as it's printed why.
pub fn step() -> Option<Option<(Radio, bool)>> {
    let starting = slot().as_mut()?;
    match &mut starting.stage {
        Stage::Off { until } => {
            if passed(*until) {
                board::set_expander_line(WL_ON, true);
                starting.stage = Stage::On { until: board::microseconds().wrapping_add(ON_MICROSECONDS) };
            }
            None
        }
        Stage::On { until } => {
            if !passed(*until) {
                return None;
            }
            let loading = super::bring_up(starting.base, starting.was_on).and_then(|(mut controller, chip)| match Loader::new(&mut controller, &chip) {
                Ok(loader) => Some(Stage::Loading { controller, chip, loader, since: board::microseconds() }),
                Err(failure) => {
                    println!("Wi-Fi: the firmware didn't start: {failure}.");
                    None
                }
            });
            match loading {
                Some(stage) => {
                    starting.stage = stage;
                    None
                }
                None => Some(finished(None)),
            }
        }
        Stage::Loading { controller, chip, loader, since } => {
            let pass = board::microseconds();
            loop {
                match loader.next(controller) {
                    Ok(false) if board::microseconds().wrapping_sub(pass) < PASS_MICROSECONDS => {}
                    Ok(false) => return None,
                    Ok(true) => break,
                    Err(failure) => {
                        println!("Wi-Fi: the firmware didn't start: {failure}.");
                        return Some(finished(None));
                    }
                }
            }
            match loader.release(controller, chip) {
                Ok((bytes, ram)) => println!(
                    "Wi-Fi: {bytes} bytes of firmware loaded into {} KB of RAM, and released, in {} ms.",
                    ram / KILOBYTE,
                    board::microseconds().wrapping_sub(*since) / MICROSECONDS_PER_MILLISECOND
                ),
                Err(failure) => {
                    println!("Wi-Fi: the firmware didn't start: {failure}.");
                    return Some(finished(None));
                }
            }
            let until = board::microseconds().wrapping_add(BOOT_MICROSECONDS);
            next(starting, |controller, chip| Stage::Booting { controller, chip, until });
            None
        }
        Stage::Booting { controller, until, .. } => match clock::fast_ready(controller) {
            Ok(false) if !passed(*until) => None,
            Ok(false) => {
                println!("Wi-Fi: the firmware didn't start: its fast clock never came.");
                Some(finished(None))
            }
            Ok(true) => {
                next(starting, |controller, chip| Stage::Booted { controller, chip });
                None
            }
            Err(error) => {
                println!("Wi-Fi: the firmware didn't start: {error:?}.");
                Some(finished(None))
            }
        },
        Stage::Booted { controller, chip } => {
            if let Err(error) = clock::hold_fast(controller).and_then(|()| firmware::talk(controller, chip)) {
                println!("Wi-Fi: the firmware didn't start: {error:?}.");
                return Some(finished(None));
            }
            let (chip, then_join) = (*chip, starting.then_join);
            let Some(Stage::Booted { mut controller, .. }) = slot().take().map(|starting| starting.stage) else { return Some(None) };
            Some(super::talk_up(&mut controller, &chip).map(|(link, mac)| (Radio::new(controller, link, mac), then_join)))
        }
    }
}

/// Moves `starting` on from a stage holding the controller and chip to the one `make` makes
/// with them.
fn next(starting: &mut Starting, make: impl FnOnce(Controller, Chip) -> Stage) {
    // A placeholder while the controller moves, which nothing sees.
    let stage = core::mem::replace(&mut starting.stage, Stage::Off { until: 0 });
    if let Stage::Loading { controller, chip, .. } | Stage::Booting { controller, chip, .. } | Stage::Booted { controller, chip } = stage {
        starting.stage = make(controller, chip);
    }
}

/// Ends the start, which got as far as `radio`.
fn finished(radio: Option<(Radio, bool)>) -> Option<(Radio, bool)> {
    *slot() = None;
    radio
}
