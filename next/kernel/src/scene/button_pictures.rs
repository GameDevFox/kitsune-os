//! Pictures of a controller's buttons, from `scripts/make-buttons.py`, for showing which one
//! to press: beside something, at a place of their own, or in a line of text, through
//! `hint.rs`.

use gip::Button;
use text_layout::pictures::Picture;

use crate::image::{self, BadImage};
use crate::video::{Color, Framebuffer};

/// More than the largest one's data.
const MAX_BYTES: usize = 2048;
/// How much of each colour a faded one keeps.
const FADED_PERCENT: u32 = 25;

/// Their width and height, as the script makes them: one size, which fits in a line of text.
/// A larger one for accessibility can come later, as a setting.
pub const PIXELS: usize = 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Full,
    /// For one that no longer leads anywhere.
    Faded,
    /// Kept at this percent of its brightness, as text throbbing beside it is.
    Percent(u32),
}

/// A picture's data.
fn picture(picture: Picture) -> &'static [u8] {
    match picture {
        Picture::A => include_bytes!("../buttons/a.bin"),
        Picture::B => include_bytes!("../buttons/b.bin"),
        Picture::X => include_bytes!("../buttons/x.bin"),
        Picture::Y => include_bytes!("../buttons/y.bin"),
        Picture::Up => include_bytes!("../buttons/up.bin"),
        Picture::Down => include_bytes!("../buttons/down.bin"),
        Picture::Left => include_bytes!("../buttons/left.bin"),
        Picture::Right => include_bytes!("../buttons/right.bin"),
        Picture::Pad => include_bytes!("../buttons/pad.bin"),
        Picture::LeftBumper => include_bytes!("../buttons/lb.bin"),
        Picture::RightBumper => include_bytes!("../buttons/rb.bin"),
        Picture::LeftTrigger => include_bytes!("../buttons/lt.bin"),
        Picture::RightTrigger => include_bytes!("../buttons/rt.bin"),
        Picture::LeftStick => include_bytes!("../buttons/ls.bin"),
        Picture::RightStick => include_bytes!("../buttons/rs.bin"),
        Picture::Menu => include_bytes!("../buttons/menu.bin"),
        Picture::View => include_bytes!("../buttons/view.bin"),
    }
}

/// A button's picture, for those that have one.
fn of_button(button: Button) -> Option<Picture> {
    Some(match button {
        Button::A => Picture::A,
        Button::B => Picture::B,
        Button::X => Picture::X,
        Button::Y => Picture::Y,
        Button::Up => Picture::Up,
        Button::Down => Picture::Down,
        Button::Left => Picture::Left,
        Button::Right => Picture::Right,
        Button::LeftBumper => Picture::LeftBumper,
        Button::RightBumper => Picture::RightBumper,
        Button::LeftStick => Picture::LeftStick,
        Button::RightStick => Picture::RightStick,
        Button::Menu => Picture::Menu,
        Button::View => Picture::View,
        Button::Guide | Button::Share => return None,
    })
}

/// Draws a darker copy, as keeping faded pictures too would take room the kernel's file on
/// the card is short of.
fn draw_darkened(framebuffer: &Framebuffer, left: isize, top: isize, data: &[u8], percent: u32) -> Result<(), BadImage> {
    let mut copy = [0; MAX_BYTES];
    let copy = copy.get_mut(..data.len()).ok_or(BadImage)?;
    copy.copy_from_slice(data);
    image::darken(copy, percent)?;
    image::draw(framebuffer, left, top, copy)
}

pub fn draw(framebuffer: &Framebuffer, left: usize, top: usize, button: Button, shade: Shade) {
    match of_button(button) {
        Some(found) => draw_picture(framebuffer, left, top, found, shade),
        None => println!("Buttons: {button:?} has no picture."),
    }
}

pub fn draw_picture(framebuffer: &Framebuffer, left: usize, top: usize, found: Picture, shade: Shade) {
    let (left, top, data) = (left as isize, top as isize, picture(found));
    let drawn = match shade {
        Shade::Full => image::draw(framebuffer, left, top, data),
        Shade::Faded => draw_darkened(framebuffer, left, top, data, FADED_PERCENT),
        Shade::Percent(percent) => draw_darkened(framebuffer, left, top, data, percent),
    }
    .is_ok();
    if !drawn {
        println!("Buttons: couldn't draw {found:?}.");
    }
}

/// Clears one drawn before.
pub fn clear(framebuffer: &Framebuffer, left: usize, top: usize, background: Color) {
    framebuffer.fill_rect(left, top, PIXELS, PIXELS, background);
}
