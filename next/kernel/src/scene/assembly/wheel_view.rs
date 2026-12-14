//! The wheel drawn over the whole editor while it's open, on black, the user's choice:
//! the groups round the left ring, for the left stick, and the chosen group's
//! instructions round the right one, for the right stick, each chosen place highlighted,
//! and what releasing inserts below them. A line from each ring's middle to a dot follows
//! its stick live, the user's idea, drawn on its own each frame so the whole screen isn't.

use editor::wheel::{direction, Direction, Sticks, Wheel, DIRECTIONS, GROUPS, NAME_MOST};
use editor::Text;
use gip::Button;

use super::{put, row_top, ACCENT, CELL_WIDTH, DIM, HELP_ROW, LEFT, ROW_HEIGHT, SELECTED_BACKGROUND, TEXT_COLOR};
use crate::input;
use crate::video::Framebuffer;

/// The rings' middles are a quarter of the way in from either side, and halfway down
/// the space above the help line; their labels' middles are this far out.
const RING_X_QUARTERS: (usize, usize) = (1, 3);
const QUARTERS: usize = 4;
const RADIUS: usize = 260;
/// A direction's lean, in thousandths: straight is 1000 along an axis, diagonal 707 on
/// both, about 1000 / √2.
const ALONG: i32 = 1000;
const DIAGONAL: i32 = 707;
const PER: i32 = 1000;
const HEADING_ROW: usize = 1;
/// Rows below the rings' middles for their captions, and for what's chosen.
const CAPTION_BELOW: usize = 11;
const CHOSEN_BELOW: usize = 14;
/// Padding round a highlighted label.
const PAD: usize = 6;
/// How far out a stick leaning all the way puts its dot, as a share of the radius: short
/// of the labels, whose nearest edges are about three quarters out.
const REACH_PERCENT: i32 = 60;
const PERCENT: i32 = 100;
const DOT: usize = 14;
/// The line's thickness.
const PEN: usize = 3;
const STICK_MOST: i32 = i16::MAX as i32;
/// The line, darker than its dot: inside the dead zone, then past it.
const LINE_DIM: crate::video::Color = 0xFF50_5050;
const LINE_LEANING: crate::video::Color = 0xFF9A_5A26;

/// Where each stick's dot's middle is drawn, left ring then right, to erase it from.
pub type Dots = [Option<(usize, usize)>; 2];

/// What the wheel reads from the controller, or nothing held if there's none.
pub fn sticks() -> Sticks {
    input::pad().map_or(Sticks::default(), |pad| Sticks {
        open: pad.buttons.held(Button::LeftBumper),
        // View takes the controller away, which shouldn't insert as letting go does.
        cancel: pad.buttons.held(Button::B) || input::system_active(),
        confirm: pad.buttons.held(Button::RightBumper),
        look: pad.buttons.held(Button::Y),
        left: (pad.left.x, pad.left.y),
        right: (pad.right.x, pad.right.y),
    })
}

/// A line `PEN` thick from `from` to `to`, a square of the pen at each step along it.
fn line(framebuffer: &Framebuffer, from: (usize, usize), to: (usize, usize), color: crate::video::Color) {
    let (dx, dy) = (to.0 as i32 - from.0 as i32, to.1 as i32 - from.1 as i32);
    let steps = dx.abs().max(dy.abs()).max(1);
    for step in 0..=steps {
        let x = from.0 as i32 + dx * step / steps - PEN as i32 / 2;
        let y = from.1 as i32 + dy * step / steps - PEN as i32 / 2;
        framebuffer.fill_rect(x as usize, y as usize, PEN, PEN, color);
    }
}

/// The dot centred on `at`.
fn dot(framebuffer: &Framebuffer, at: (usize, usize), color: crate::video::Color) {
    framebuffer.fill_rect(at.0 - DOT / 2, at.1 - DOT / 2, DOT, DOT, color);
}

fn ring_middles(framebuffer: &Framebuffer) -> [usize; 2] {
    [framebuffer.width * RING_X_QUARTERS.0 / QUARTERS, framebuffer.width * RING_X_QUARTERS.1 / QUARTERS]
}

fn middle_mark(framebuffer: &Framebuffer, middle: usize) {
    centred(framebuffer, middle, ring_y() - ROW_HEIGHT / 2, b"+", DIM);
}

/// Moves each ring's line and dot to where its stick leans, up and right positive: grey
/// inside the dead zone, orange past it. `dots` is where they were, and becomes where
/// they are.
pub fn draw_sticks(framebuffer: &Framebuffer, dots: &mut Dots, sticks: [(i16, i16); 2]) {
    let reach = RADIUS as i32 * REACH_PERCENT / PERCENT;
    for ((middle, drawn), (x, y)) in ring_middles(framebuffer).into_iter().zip(dots.iter_mut()).zip(sticks) {
        let centre = (middle, ring_y());
        let at = ((middle as i32 + i32::from(x) * reach / STICK_MOST) as usize, (ring_y() as i32 - i32::from(y) * reach / STICK_MOST) as usize);
        if *drawn == Some(at) {
            continue;
        }
        if let Some(was) = drawn.take() {
            line(framebuffer, centre, was, crate::video::BLACK);
            dot(framebuffer, was, crate::video::BLACK);
            middle_mark(framebuffer, middle);
        }
        let leaning = direction(x, y).is_some();
        line(framebuffer, centre, at, if leaning { LINE_LEANING } else { LINE_DIM });
        dot(framebuffer, at, if leaning { ACCENT } else { DIM });
        *drawn = Some(at);
    }
}

/// Where a direction points, right and down positive, as on the screen.
fn lean(direction: Direction) -> (i32, i32) {
    match direction {
        Direction::Up => (0, -ALONG),
        Direction::UpRight => (DIAGONAL, -DIAGONAL),
        Direction::Right => (ALONG, 0),
        Direction::DownRight => (DIAGONAL, DIAGONAL),
        Direction::Down => (0, ALONG),
        Direction::DownLeft => (-DIAGONAL, DIAGONAL),
        Direction::Left => (-ALONG, 0),
        Direction::UpLeft => (-DIAGONAL, -DIAGONAL),
    }
}

/// The rings' middle row's top, halfway down above the help line.
fn ring_y() -> usize {
    row_top(HELP_ROW) / 2
}

/// Draws `text` with its middle at `x`, on the row whose top is `top`.
fn centred(framebuffer: &Framebuffer, x: usize, top: usize, text: &[u8], color: crate::video::Color) {
    crate::scene::hint::draw(framebuffer, x.saturating_sub(crate::scene::hint::width(text) / 2), top, text, color);
}

/// Draws `label` centred on the ring at `middle_x` in `direction`, highlighted if chosen.
fn label(framebuffer: &Framebuffer, middle_x: usize, direction: Direction, label: &[u8], chosen: bool) {
    let (across, down) = lean(direction);
    let x = middle_x as i32 + across * RADIUS as i32 / PER;
    let y = ring_y() as i32 + down * RADIUS as i32 / PER;
    let width = label.len() * CELL_WIDTH;
    let (left, top) = ((x - width as i32 / 2) as usize, (y - ROW_HEIGHT as i32 / 2) as usize);
    if chosen {
        framebuffer.fill_rect(left - PAD, top, width + 2 * PAD, ROW_HEIGHT, SELECTED_BACKGROUND);
    }
    crate::text::draw_scaled(framebuffer, left, top, 1, label, if chosen { ACCENT } else { TEXT_COLOR });
}

pub fn draw(framebuffer: &Framebuffer, wheel: &Wheel) {
    let [left_ring, right_ring] = ring_middles(framebuffer);
    put(framebuffer, LEFT, HEADING_ROW, b"Insert with the sticks", ACCENT);
    for middle in [left_ring, right_ring] {
        middle_mark(framebuffer, middle);
    }
    for direction in DIRECTIONS {
        if let Some(group) = &GROUPS[direction as usize] {
            let name = &group.name.as_bytes()[..group.name.len().min(NAME_MOST)];
            label(framebuffer, left_ring, direction, name, wheel.group() == Some(direction));
        }
    }
    if let Some(group) = wheel.group().and_then(|direction| GROUPS[direction as usize].as_ref()) {
        for direction in DIRECTIONS {
            if let Some(mnemonic) = group.items[direction as usize] {
                label(framebuffer, right_ring, direction, mnemonic.as_bytes(), wheel.item() == Some(direction));
            }
        }
    }
    let below = |rows: usize| ring_y() - ROW_HEIGHT / 2 + rows * ROW_HEIGHT;
    centred(framebuffer, left_ring, below(CAPTION_BELOW), b"{LS} group", DIM);
    centred(framebuffer, right_ring, below(CAPTION_BELOW), b"{RS} instruction", DIM);
    // The longest mnemonic, a colon and a space, and its short description.
    let mut chosen = Text::<{ 8 + editor::reference::SHORT_MOST }>::new();
    let _ = match wheel.chosen() {
        Some(mnemonic) => {
            let short = editor::reference::find(mnemonic).map_or("", |entry| entry.short);
            core::fmt::Write::write_fmt(&mut chosen, format_args!("{mnemonic}: {short}"))
        }
        None => core::fmt::Write::write_str(&mut chosen, "Nothing chosen yet"),
    };
    centred(framebuffer, framebuffer.width / 2, below(CHOSEN_BELOW), chosen.as_bytes(), if wheel.chosen().is_some() { ACCENT } else { DIM });
}
