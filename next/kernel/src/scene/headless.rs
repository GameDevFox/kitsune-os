//! The main loop for when there's no screen: input and the network still get attention,
//! and nothing is drawn.

use protocol::Command;

use crate::input::{self, Action, Event};
use crate::{checks, console, devices, net, integrity, upload, wifi};

/// Keeps handling input forever, for when there's no screen to do anything else with:
/// typing is echoed, and commands that only draw are dropped.
pub fn run_without_screen() -> ! {
    loop {
        console::echo_pending_input();
        while let Some(event) = input::take() {
            match event {
                Event::Action(Action::Confirm) => console::type_key(b'\n'),
                Event::Action(action) => action.typed().into_iter().for_each(console::type_key),
                Event::Replace(_) => {}
            }
        }
        net::report();
        wifi::poll();
        integrity::poll();
        upload::give_up_if_stalled();
        // With no screen, there's nothing to draw them on.
        if let Some(size) = upload::take_images() {
            upload::images_used(size, false);
        }
        let _ = console::take_mouse();
        match console::take_command() {
            Some(Command::RunChecks) => checks::run_all(),
            Some(Command::PrintDeviceTree) => devices::print_all(),
            _ => {}
        }
    }
}
