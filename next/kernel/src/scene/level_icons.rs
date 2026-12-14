//! The Levels list's icons, from `scripts/make-icons.py`, the user's choices on 2026-12-12:
//! what kind each is, and how far the learner's got with it; and on 2026-12-13, a tile for
//! each set.

use levels::progress::Status;
use levels::worlds::Set;
use levels::Activity;

use crate::image;
use crate::video::Framebuffer;

/// Their width and height, as the script makes them: twice the button pictures', to sit
/// beside the list's text, which is drawn at twice size.
pub const PIXELS: usize = 56;

/// What a level is, which its icon shows.
#[derive(Clone, Copy)]
pub enum Kind {
    Lesson,
    Coding,
    Hands,
}

pub fn kind(activity: &Activity) -> Kind {
    match activity {
        Activity::Lesson(_) => Kind::Lesson,
        Activity::Code(_) => Kind::Coding,
        Activity::Hands(_) => Kind::Hands,
    }
}

/// Aki's speech bubble for a lesson, a terminal's prompt for a level with code, a switch for
/// one done by hand.
fn of_kind(kind: Kind) -> &'static [u8] {
    match kind {
        Kind::Lesson => include_bytes!("../icons/lesson.bin"),
        Kind::Coding => include_bytes!("../icons/coding.bin"),
        Kind::Hands => include_bytes!("../icons/hands.bin"),
    }
}

/// A dim dot for one not done yet, a star for one passed, an outlined check for one the
/// learner said they already know.
fn of_status(status: Status) -> &'static [u8] {
    match status {
        Status::New => include_bytes!("../icons/new.bin"),
        Status::Passed => include_bytes!("../icons/passed.bin"),
        Status::Known => include_bytes!("../icons/known.bin"),
    }
}

/// A white symbol on the set's colour.
fn of_set(set: Set) -> &'static [u8] {
    match set {
        Set::GettingAround => include_bytes!("../icons/set-getting-around.bin"),
        Set::Numbers => include_bytes!("../icons/set-numbers.bin"),
        Set::Arithmetic => include_bytes!("../icons/set-arithmetic.bin"),
        Set::Bits => include_bytes!("../icons/set-bits.bin"),
        Set::Choosing => include_bytes!("../icons/set-choosing.bin"),
        Set::Loops => include_bytes!("../icons/set-loops.bin"),
        Set::Memory => include_bytes!("../icons/set-memory.bin"),
        Set::Memory2 => include_bytes!("../icons/set-memory-2.bin"),
        Set::Functions => include_bytes!("../icons/set-functions.bin"),
        Set::Races => include_bytes!("../icons/set-races.bin"),
        Set::Hardware => include_bytes!("../icons/set-hardware.bin"),
    }
}

fn draw(framebuffer: &Framebuffer, left: usize, top: usize, data: &[u8]) {
    if image::draw(framebuffer, left as isize, top as isize, data).is_err() {
        println!("Levels: couldn't draw an icon.");
    }
}

pub fn draw_kind(framebuffer: &Framebuffer, left: usize, top: usize, kind: Kind) {
    draw(framebuffer, left, top, of_kind(kind));
}

pub fn draw_set(framebuffer: &Framebuffer, left: usize, top: usize, set: Set) {
    draw(framebuffer, left, top, of_set(set));
}

pub fn draw_status(framebuffer: &Framebuffer, left: usize, top: usize, status: Status) {
    draw(framebuffer, left, top, of_status(status));
}
