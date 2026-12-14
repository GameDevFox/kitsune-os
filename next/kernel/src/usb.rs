//! The USB keyboards, mice and game controllers `pcie::check` started, at boot or from the
//! checks, kept running afterwards: their keys, buttons and right stick go to the active
//! scene, as actions through the `actions` crate's tables, and their movement to the cursor.

use core::cell::UnsafeCell;

use crate::console;
use crate::input;
use crate::xhci::{Input, Usb};

struct Shared(UnsafeCell<Option<Usb>>);

// SAFETY: the kernel runs on one core with interrupts masked, so nothing can use this at
// the same time. That must change if either of those does.
unsafe impl Sync for Shared {}

static USB: Shared = Shared(UnsafeCell::new(None));

fn usb() -> &'static mut Option<Usb> {
    // SAFETY: see `Shared`, and no caller keeps this across another call to it.
    unsafe { &mut *USB.0.get() }
}

/// Keeps `usb` running, for `poll` to read.
pub fn keep(usb_devices: Usb) {
    *usb() = Some(usb_devices);
}

/// Stops the controller, if it's running, before the checks reset the bridge under it.
pub fn stop() {
    input::forget_pad();
    if let Some(running) = usb().take() {
        if !running.stop() {
            println!("USB: the controller didn't halt when stopped.");
        }
    }
}

/// Hands on whatever the keyboards, mice and controllers have sent, without waiting.
pub fn poll() {
    let Some(running) = usb().as_mut() else { return };
    running.poll(&mut |usb_input| match usb_input {
        Input::Key(key) => input::press_key(key),
        Input::KeyUp(key) => input::release_key(key),
        Input::Move { x, y } => console::move_mouse(x, y),
        Input::Pad(reported) => input::set_pad(reported),
        Input::Unplugged => input::forget_pad(),
        Input::Action(action) => input::push_from_controller(action),
    });
}
