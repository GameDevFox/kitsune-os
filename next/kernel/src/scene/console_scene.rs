//! The Console: what the kernel prints, across the whole screen, starting with the newest
//! of what it printed before, then live, and typing to it, as over serial. Opened for the
//! menu's Checks, it runs them once it's showing. Escape goes back to the Menu.

use super::{Next, Which};
use crate::input::Action;
use crate::video::{Framebuffer, BLACK};
use crate::{checks, console, display};
use actions::device::ByDevice;
use super::about::same;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"The console, where the kernel says what it's doing.");

pub struct Console {
    /// Whether to run the checks on the next frame, once the screen shows the console.
    run_checks: bool,
}

impl Console {
    pub fn show(framebuffer: &Framebuffer, run_checks: bool) -> Self {
        let console = Self { run_checks };
        console.uncover(framebuffer);
        console
    }

    /// Takes the text off the screen while something covers part of it, as it's drawn at any
    /// time and would go over the top.
    pub fn cover(&self) {
        console::detach_screen();
    }

    /// Draws it all, with whatever was printed while it was covered.
    pub fn uncover(&self, framebuffer: &Framebuffer) {
        framebuffer.fill(BLACK);
        console::attach_screen(display::both(framebuffer), text_layout::MAX_COLUMNS);
        console::draw_history();
    }

    /// Takes the console's text off the screen.
    pub fn hide(self) {
        console::detach_screen();
    }

    pub fn frame(&mut self, actions: &[Action]) -> Next {
        if core::mem::take(&mut self.run_checks) {
            checks::run_all();
        }
        for &action in actions {
            match action {
                Action::Confirm => console::type_key(b'\n'),
                _ => action.typed().into_iter().for_each(console::type_key),
            }
        }
        Next::Stay
    }

    /// A page command goes on to the Playground and takes effect there, as at the Menu.
    pub fn command(&self) -> Next {
        Next::Push(Which::Playground)
    }
}
