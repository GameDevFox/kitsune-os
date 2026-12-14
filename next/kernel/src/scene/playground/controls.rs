//! The Playground's right trigger: a code for each thing about Aki, and the cube, each
//! drawn beside what it changes with what it is now. A tap goes on to the next, round to
//! the first again, so the codes stay up while RT's held, to go on tapping.

use core::fmt::Write;

use actions::codes::{Codes, Offers, BUTTONS};
use actions::system::Trigger;
use protocol::{Eyes, Mouth, Pose, ALL_EYES, ALL_MOUTHS, ALL_POSES};

use super::super::hint;
use crate::aki::{self, CENTERED};
use crate::pictures::{Chosen, LOGO_CENTER_Y, LOGO_CENTER_X};
use crate::square;
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};

/// What a code changes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Glasses,
    Pose,
    Eyes,
    Mouth,
    Ears,
    /// Which version of her is drawn.
    Look,
    Cube,
    /// Whether she's on the screen, sliding off it to the right, or back.
    Slide,
}

/// In `BUTTONS`' order, so a code's button is, as the user chose on 2026-12-11: A her pose,
/// B her mouth, X her eyes, Y her glasses, Up her ears at the top, Down her look, Left the
/// cube, which is on her left, and Right sliding her off to the right.
pub const CONTROLS: [Control; 8] = [Control::Pose, Control::Mouth, Control::Eyes, Control::Glasses, Control::Ears, Control::Look, Control::Cube, Control::Slide];
const _: () = assert!(CONTROLS.len() <= BUTTONS.len());

/// They stay up after a code, while RT's still held, to tap again.
pub const OFFERS: Offers = Offers { right: Codes::One(CONTROLS.len()), follow_on: Some(Trigger::Right), ..Offers::NONE };

/// Which cube is turning in the logo's place, if either.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CubeShown {
    Off,
    Cpu,
    Gpu,
}

/// Everything the labels show.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub aki: Chosen,
    pub cube: CubeShown,
    pub on_screen: bool,
}

const LABEL_COLOR: Color = 0xFFE8_E0D8;
/// Between her picture's right edge, or the square's reach, and a label.
const GAP: usize = 24;
/// The labels beside her start here, past her picture, where the screen is black.
const LABELS_LEFT: usize = (CENTERED.0 + aki::WIDTH) as usize + GAP;
/// The cube's ends here, left of where the square circles the logo.
const CUBE_RIGHT: usize = LOGO_CENTER_X - square::REACH - GAP;
/// The widest a label gets, in cells, which is what's blanked to take one away: beside her,
/// the longest, `{A} pose (4/4): relaxed hands`, is 28, and on the left, where there's less
/// room, `{Right} on screen: yes` is 20.
const MOST_COLUMNS: usize = 30;
const MOST_LEFT_COLUMNS: usize = 24;
const CELL_WIDTH: usize = 16;
const MOST_WIDTH: usize = MOST_COLUMNS * CELL_WIDTH;
const MOST_LEFT_WIDTH: usize = MOST_LEFT_COLUMNS * CELL_WIDTH;
/// The glasses' label sits a row above the eyes', both at her eyes.
const ROW: isize = 36;
/// Her body's labels: well down it, below her hand.
const POSE_TOP: isize = 520;
const LOOK_TOP: isize = POSE_TOP + 2 * ROW;

const _: () = assert!(CUBE_RIGHT >= MOST_LEFT_WIDTH);
const _: () = assert!(LABELS_LEFT + MOST_WIDTH <= crate::SCREEN_WIDTH as usize);

/// Where a control's label's top is, on the screen.
fn top(control: Control) -> usize {
    let on_her = |y: isize| (CENTERED.1 + y).max(0) as usize;
    match control {
        Control::Ears => on_her(aki::EARS_AT.1),
        Control::Glasses => on_her(aki::EYES_AT.1 - ROW),
        Control::Eyes => on_her(aki::EYES_AT.1),
        Control::Mouth => on_her(aki::MOUTH_AT.1),
        Control::Pose => POSE_TOP as usize,
        Control::Look => LOOK_TOP as usize,
        Control::Cube => LOGO_CENTER_Y - text::height(1) / 2,
        // Under the cube's, on the left, which she never slides across.
        Control::Slide => (LOGO_CENTER_Y - text::height(1) / 2) + 2 * ROW as usize,
    }
}

/// A label's text, as `{X} eyes (3/5): sparkle`, in a buffer of its own.
struct Line {
    bytes: [u8; MOST_COLUMNS * 2],
    length: usize,
}

impl Write for Line {
    fn write_str(&mut self, part: &str) -> core::fmt::Result {
        let end = self.length + part.len();
        let room = self.bytes.get_mut(self.length..end).ok_or(core::fmt::Error)?;
        room.copy_from_slice(part.as_bytes());
        self.length = end;
        Ok(())
    }
}

const BUTTON_CODES: [&str; BUTTONS.len()] = ["{A}", "{B}", "{X}", "{Y}", "{Up}", "{Down}", "{Left}", "{Right}"];

fn on_or_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn eyes_name(eyes: Eyes) -> &'static str {
    match eyes {
        Eyes::Open => "open",
        Eyes::Happy => "happy",
        Eyes::Sparkle => "sparkle",
        Eyes::Embarrassed => "embarrassed",
        Eyes::Angry => "angry",
    }
}

fn mouth_name(mouth: Mouth) -> &'static str {
    match mouth {
        Mouth::Open => "open",
        Mouth::Closed => "closed",
        Mouth::Smile => "smile",
        Mouth::LargeSmile => "large smile",
        Mouth::Grin => "grin",
        Mouth::Pout => "pout",
        Mouth::Angry => "angry",
    }
}

fn pose_name(pose: Pose) -> &'static str {
    match pose {
        Pose::Gesture => "gesture",
        Pose::Pointing => "pointing",
        Pose::JoinedHands => "joined hands",
        Pose::RelaxedHands => "relaxed hands",
    }
}

/// As `Command::ShowAki` numbers them.
const LOOKS: [&str; aki::VERSIONS.len()] = ["original", "PC-98", "PC-98 x2", "PC-98 x4"];

/// Where `value` is among `all`, counting from 1, and how many there are.
fn place_of<T: PartialEq>(all: &[T], value: T) -> Option<(usize, usize)> {
    all.iter().position(|each| *each == value).map(|place| (place + 1, all.len()))
}

const CUBES: [CubeShown; 3] = [CubeShown::Off, CubeShown::Cpu, CubeShown::Gpu];

/// Which of how many a control with more than two values is on, as `(3, 5)`.
fn count(control: Control, shown: Shown) -> Option<(usize, usize)> {
    let aki = shown.aki;
    match control {
        Control::Eyes => place_of(&ALL_EYES, aki.eyes),
        Control::Mouth => place_of(&ALL_MOUTHS, aki.mouth),
        Control::Pose => place_of(&ALL_POSES, aki.pose),
        Control::Look => aki.version.map(|version| (version + 1, aki::VERSIONS.len())),
        Control::Cube => place_of(&CUBES, shown.cube),
        Control::Glasses | Control::Ears | Control::Slide => None,
    }
}

fn label(place: usize, control: Control, shown: Shown) -> Line {
    let mut line = Line { bytes: [0; MOST_COLUMNS * 2], length: 0 };
    let aki = shown.aki;
    let (name, value) = match control {
        Control::Glasses => ("glasses", on_or_off(aki.glasses)),
        Control::Ears => ("ears", on_or_off(aki.ears)),
        Control::Eyes => ("eyes", eyes_name(aki.eyes)),
        Control::Mouth => ("mouth", mouth_name(aki.mouth)),
        Control::Pose => ("pose", pose_name(aki.pose)),
        Control::Look => ("look", aki.version.and_then(|version| LOOKS.get(version).copied()).unwrap_or("none")),
        Control::Cube => ("cube", match shown.cube {
            CubeShown::Off => "off",
            CubeShown::Cpu => "CPU",
            CubeShown::Gpu => "GPU",
        }),
        Control::Slide => ("on screen", if shown.on_screen { "yes" } else { "no" }),
    };
    // It fits, as MOST_COLUMNS allows for the longest.
    let _ = write!(line, "{} {name}", BUTTON_CODES[place]);
    if let Some((at, of)) = count(control, shown) {
        let _ = write!(line, " ({at}/{of})");
    }
    let _ = write!(line, ": {value}");
    line
}

/// Where a label's left is, and the most it can cover.
fn left(control: Control) -> (usize, usize) {
    match control {
        Control::Cube | Control::Slide => (CUBE_RIGHT - MOST_LEFT_WIDTH, MOST_LEFT_WIDTH),
        _ => (LABELS_LEFT, MOST_WIDTH),
    }
}

/// Draws every label, showing `shown`, in place of what was there, or takes them away.
pub fn draw(framebuffer: &Framebuffer, shown: Option<Shown>) {
    for (place, &control) in CONTROLS.iter().enumerate() {
        let ((left, width), top) = (left(control), top(control));
        framebuffer.fill_rect(left, top, width, text::height(1), BLACK);
        let Some(shown) = shown else { continue };
        let line = label(place, control, shown);
        let text = &line.bytes[..line.length];
        // Those on the left end at the square's side, so they're drawn right to left.
        let left = match control {
            Control::Cube | Control::Slide => CUBE_RIGHT - hint::width(text),
            _ => left,
        };
        hint::draw(framebuffer, left, top, text, LABEL_COLOR);
    }
}

/// The hint that they're there, at the bottom right, as RT is on the right. It only invites,
/// leaving what RT does to be found: see "Discovery first" in `docs/vision.md`.
pub const HINT: &[u8] = b"Hold {RT}";

pub fn draw_hint(framebuffer: &Framebuffer) {
    let top = framebuffer.height - GAP - text::height(1);
    let left = framebuffer.width - GAP - hint::width(HINT);
    hint::draw(framebuffer, left, top, HINT, LABEL_COLOR);
}
