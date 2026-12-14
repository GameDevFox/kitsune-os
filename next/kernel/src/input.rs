//! Input as actions, for whichever scene is active: from USB keyboards, bytes typed over
//! serial or the network, and game controllers' buttons and right stick, each through the
//! `actions` crate's tables, so scenes never see which device it was. And a game
//! controller's whole state as it is now, for what actions can't carry, such as the
//! wheel's sticks. The mouse's movement still goes through `console`, and the page's commands too.
//!
//! The protocol's virtual keys, controller and actions come in here as well, from `router`.

use core::cell::UnsafeCell;

use actions::codes::{Offers, Open};
use actions::digits::Digits;
use actions::device::{Device, LastUsed};
use actions::pad::{Reported, VirtualPad};
use actions::system::{Panel, State};
use actions::system_key::{KeyState, Pressed};
use actions::wild::WildShown;

pub use actions::Action;
pub use hid_report::keyboard::Key;
use scenes::Which;

use crate::time::uptime_microseconds;

/// Events waiting for the scene, more than a frame's typing. Any beyond are dropped.
const QUEUE_KEYS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Action(Action),
    /// Puts a scene in place of the one showing. It waits its turn among the actions, so
    /// those before it go to the old scene, and those after to the new one.
    Replace(Which),
}

struct Queue {
    events: [Option<Event>; QUEUE_KEYS],
    /// Where the oldest event is, and how many there are.
    first: usize,
    length: usize,
}

struct Shared(UnsafeCell<Queue>);

// SAFETY: the kernel runs on one core with interrupts masked, so nothing can use this at
// the same time. That must change if either of those does.
unsafe impl Sync for Shared {}

static QUEUE: Shared = Shared(UnsafeCell::new(Queue { events: [None; QUEUE_KEYS], first: 0, length: 0 }));

fn queue() -> &'static mut Queue {
    // SAFETY: see `Shared`, and no caller keeps this across another call to it.
    unsafe { &mut *QUEUE.0.get() }
}

struct SharedLastUsed(UnsafeCell<LastUsed>);

// SAFETY: as for `Shared`.
unsafe impl Sync for SharedLastUsed {}

static LAST_USED: SharedLastUsed = SharedLastUsed(UnsafeCell::new(LastUsed::new()));

fn last_used() -> &'static mut LastUsed {
    // SAFETY: see `Shared`, and no caller keeps this across another call to it.
    unsafe { &mut *LAST_USED.0.get() }
}

/// The device to show instructions for.
pub fn device() -> Device {
    last_used().shown()
}

/// Moves `device` on to the one last used, returning whether that changes it. For the main
/// loop, between frames.
pub fn catch_up_device() -> bool {
    last_used().catch_up()
}

/// Counts the system button as using the controller from when it's pressed, as it asks for
/// nothing until it's let go, and its panel's buttons mustn't show beside a scene's keys.
fn note_system(state: State) {
    if state.active() {
        last_used().used(Device::Controller);
    }
}

/// Queues what a controller, real or virtual, newly asks for.
pub fn push_from_controller(action: Action) {
    last_used().used(Device::Controller);
    push(Event::Action(action));
}

struct SharedOffers(UnsafeCell<Offers>);

// SAFETY: as for `Shared`.
unsafe impl Sync for SharedOffers {}

/// The codes the scene showing has on each trigger.
static OFFERS: SharedOffers = SharedOffers(UnsafeCell::new(Offers::NONE));

pub fn set_offers(offers: Offers) {
    // SAFETY: see `Shared`, and nothing keeps a reference to it.
    unsafe { *OFFERS.0.get() = offers };
}

pub fn offers() -> Offers {
    // SAFETY: as in `set_offers`.
    unsafe { *OFFERS.0.get() }
}

struct SharedKey(UnsafeCell<KeyState>);

// SAFETY: as for `Shared`.
unsafe impl Sync for SharedKey {}

/// The keyboard's system key, Esc, on any keyboard.
static SYSTEM_KEY: SharedKey = SharedKey(UnsafeCell::new(KeyState::Idle));

fn system_key() -> &'static mut KeyState {
    // SAFETY: see `Shared`, and no caller keeps this across another call to it.
    unsafe { &mut *SYSTEM_KEY.0.get() }
}

/// Queues what `key` does, pressed and let go at once, as from a source that can't tell
/// when it's let go, such as serial.
pub fn push_key(key: Key) {
    let now = uptime_microseconds();
    let (pressed, released) = system_key().tap(key, now);
    take_pressed(key, pressed);
    released.into_iter().for_each(push_from_keyboard);
}

/// Queues what pressing `key` does, on a keyboard that says when it's let go.
pub fn press_key(key: Key) {
    let pressed = system_key().press(key, uptime_microseconds());
    take_pressed(key, pressed);
}

/// Queues what letting go of `key` does.
pub fn release_key(key: Key) {
    system_key().release(key, uptime_microseconds()).into_iter().for_each(push_from_keyboard);
}

fn take_pressed(key: Key, pressed: Pressed) {
    match pressed {
        Pressed::Scene => {
            // While codes show, or digits, which are a controller's, so do its instructions.
            if codes().is_none() && offers().digits != Digits::Open {
                last_used().used(Device::Keyboard);
            }
            push(Event::Action(actions::key_pressed(key)));
        }
        // From when it's pressed, as its panel mustn't show beside a controller's help.
        Pressed::System(None) => last_used().used(Device::Keyboard),
        Pressed::System(Some(action)) => push_from_keyboard(action),
    }
}

fn push_from_keyboard(action: Action) {
    last_used().used(Device::Keyboard);
    push(Event::Action(action));
}

pub fn push(event: Event) {
    let queue = queue();
    if queue.length < QUEUE_KEYS {
        queue.events[(queue.first + queue.length) % QUEUE_KEYS] = Some(event);
        queue.length += 1;
    }
}

/// A real controller, as of its latest packet.
struct SharedPad(UnsafeCell<Option<Reported>>);

// SAFETY: as for `Shared`.
unsafe impl Sync for SharedPad {}

static PAD: SharedPad = SharedPad(UnsafeCell::new(None));

/// Where a real controller's latest state is, for the memory viewer's places.
pub fn pad_address() -> u64 {
    PAD.0.get() as u64
}

/// Keeps how a game controller is as of its latest packet. With more than one, the last to
/// send wins.
pub fn set_pad(reported: Reported) {
    note_system(reported.system);
    // SAFETY: see `Shared`, and nothing keeps a reference to it.
    unsafe { *PAD.0.get() = Some(reported) };
}

/// Lets go of whatever a real controller held, as it may have gone while holding it. One
/// still there says so again with its next packet.
pub fn forget_pad() {
    // SAFETY: as in `set_pad`.
    unsafe { *PAD.0.get() = None };
}

struct SharedVirtualPad(UnsafeCell<VirtualPad>);

// SAFETY: as for `Shared`.
unsafe impl Sync for SharedVirtualPad {}

static VIRTUAL_PAD: SharedVirtualPad = SharedVirtualPad(UnsafeCell::new(VirtualPad::new()));

/// Takes in the virtual controller's state, as a real one's packet is.
pub fn virtual_pad(pad: gip::Pad) {
    // SAFETY: see `Shared`, and nothing keeps a reference to it.
    let virtual_pad = unsafe { &mut *VIRTUAL_PAD.0.get() };
    virtual_pad.report(pad, uptime_microseconds(), &offers()).for_each(push_from_controller);
    note_system(virtual_pad.system(uptime_microseconds()));
}

/// The state of the virtual controller while it's holding anything, as a real one's sticks
/// are never quite still and would let go for it, or else the latest of a real one, if any
/// has sent one.
pub fn pad() -> Option<gip::Pad> {
    // SAFETY: as in `virtual_pad` and `set_pad`.
    let (virtual_pad, real) = unsafe { (&*VIRTUAL_PAD.0.get(), *PAD.0.get()) };
    virtual_pad.held(uptime_microseconds()).or(real.map(|reported| reported.pad))
}

/// Where the system button has got to, on whichever controller is using it.
fn system() -> State {
    // SAFETY: as in `virtual_pad` and `set_pad`.
    let (virtual_pad, real) = unsafe { (&*VIRTUAL_PAD.0.get(), *PAD.0.get()) };
    let virtual_state = virtual_pad.system(uptime_microseconds());
    if virtual_state.active() { virtual_state } else { real.map_or(State::Idle, |reported| reported.system) }
}

/// The trigger whose codes are open, on any controller, so the scene shows them.
pub fn codes() -> Option<Open> {
    // SAFETY: as in `virtual_pad` and `set_pad`.
    let (virtual_pad, real) = unsafe { (&*VIRTUAL_PAD.0.get(), *PAD.0.get()) };
    virtual_pad.codes(uptime_microseconds()).or(real.and_then(|reported| reported.codes))
}

/// The wild menu, while RB's held on any controller typing a word in the word editor.
pub fn wild() -> Option<WildShown> {
    // SAFETY: as in `virtual_pad` and `set_pad`.
    let (virtual_pad, real) = unsafe { (&*VIRTUAL_PAD.0.get(), *PAD.0.get()) };
    virtual_pad.wild(uptime_microseconds()).or(real.and_then(|reported| reported.wild))
}

/// Whether the system button has the controller, or Esc the keyboard, so what a scene was
/// doing with it stops.
pub fn system_active() -> bool {
    system().active() || system_key().active()
}

/// What the system button or key shows over the scene now, if anything, and for which
/// device.
pub fn system_panel() -> Option<(Panel, Device)> {
    let now = uptime_microseconds();
    let keyboard = system_key().panel(now).map(|panel| (panel, Device::Keyboard));
    keyboard.or_else(|| system().panel(now).map(|panel| (panel, Device::Controller)))
}

/// The oldest event waiting, if any.
pub fn take() -> Option<Event> {
    let queue = queue();
    if queue.length == 0 {
        return None;
    }
    let event = queue.events[queue.first].take();
    queue.first = (queue.first + 1) % QUEUE_KEYS;
    queue.length -= 1;
    event
}
