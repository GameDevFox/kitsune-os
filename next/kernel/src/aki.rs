//! Aki herself: her versions, the layers drawn over her body, which make her face and her
//! extras, and drawing her wherever she is. `pictures.rs` decides what she looks like when.

use protocol::{Eyes, Mouth, Pose};

use crate::assets::{self, Assets};
use crate::image::{self, Area, Blanking};
use crate::video::{Framebuffer, BLACK};

/// Where her top-left corner is on the screen, which can be off it.
pub type At = (isize, isize);
/// Where she usually stands: low enough that her ears, which reach above her picture,
/// clear the top of the screen by `EARS_MARGIN`. She's taller than the screen, so she's
/// clipped at the bottom.
pub const HOME: At = (1152, EARS_MARGIN - EARS_TOP);
const EARS_MARGIN: isize = 16;
/// Her picture's width, every version's: `aki/base.png`'s.
pub const WIDTH: isize = 775;
/// Where she stands in the middle of the screen, as high as at `HOME`.
pub const CENTERED: At = ((crate::SCREEN_WIDTH as isize - WIDTH) / 2, HOME.1);
/// Where her eyes are on her, for things put beside them: the original's.
pub const EYES_AT: At = (VERSIONS[0].eyes_left, VERSIONS[0].eyes_top);
pub const MOUTH_AT: At = (VERSIONS[0].mouth_left, VERSIONS[0].mouth_top);
pub const EARS_AT: At = (EARS_LEFT, EARS_TOP);

/// A version of Aki: the first of its slots, as `assets` numbers them, and where its
/// layers go, relative to her. A position can differ between versions, as a layer is cut
/// out along whole blocks. `scripts/make-assets.py` must agree, which
/// `scripts/test_pc98.py` checks.
pub struct Version {
    slots: usize,
    /// Whether it has the extras, expressions and ears, and the other poses. Without them,
    /// their slots are empty.
    extras: bool,
    poses: bool,
    mouth_left: isize,
    mouth_top: isize,
    eyes_left: isize,
    eyes_top: isize,
}

#[rustfmt::skip]
pub const VERSIONS: [Version; 4] = [
    Version { slots: assets::AKI_ORIGINAL, extras: true, poses: true, mouth_left: 366, mouth_top: 215, eyes_left: 304, eyes_top: 133 },
    Version { slots: assets::AKI, extras: true, poses: false, mouth_left: 366, mouth_top: 215, eyes_left: 304, eyes_top: 133 },
    Version { slots: assets::AKI_X2, extras: false, poses: false, mouth_left: 366, mouth_top: 214, eyes_left: 304, eyes_top: 132 },
    Version { slots: assets::AKI_X4, extras: false, poses: false, mouth_left: 364, mouth_top: 212, eyes_left: 304, eyes_top: 132 },
];

/// Where the cat ears go, and their size, which only versions at full size have, so the
/// same for all of them. They reach above her picture.
const EARS_LEFT: isize = 269;
const EARS_TOP: isize = -21;
const EARS_WIDTH: isize = 218;
const EARS_HEIGHT: isize = 112;

// Her mouths, in the order of their slots.
pub const MOUTH_CLOSED: usize = 0;
pub const MOUTH_HALF_OPEN: usize = 1;
pub const MOUTH_OPEN: usize = 2;
const MOUTH_SMILE: usize = 3;
const MOUTH_LARGE_SMILE: usize = 4;
const MOUTH_GRIN: usize = 5;
const MOUTH_POUT: usize = 6;
const MOUTH_ANGRY: usize = 7;
// Her eyes, in the order of their slots, which then repeat with glasses.
pub const EYES_OPEN: usize = 0;
pub const EYES_HALF_OPEN: usize = 1;
pub const EYES_CLOSED: usize = 2;
const EYES_HAPPY: usize = 3;
const EYES_SPARKLE: usize = 4;
const EYES_EMBARRASSED: usize = 5;
const EYES_ANGRY: usize = 6;
const EYES_WITH_GLASSES: usize = 7;
/// Mouths and eyes from here on are expressions, which only some versions have.
const EXPRESSIONS_FROM: usize = 3;

pub const fn mouth_layer(mouth: Mouth) -> usize {
    match mouth {
        Mouth::Open => MOUTH_OPEN,
        Mouth::Closed => MOUTH_CLOSED,
        Mouth::Smile => MOUTH_SMILE,
        Mouth::LargeSmile => MOUTH_LARGE_SMILE,
        Mouth::Grin => MOUTH_GRIN,
        Mouth::Pout => MOUTH_POUT,
        Mouth::Angry => MOUTH_ANGRY,
    }
}

pub const fn eyes_layer(eyes: Eyes) -> usize {
    match eyes {
        Eyes::Open => EYES_OPEN,
        Eyes::Happy => EYES_HAPPY,
        Eyes::Sparkle => EYES_SPARKLE,
        Eyes::Embarrassed => EYES_EMBARRASSED,
        Eyes::Angry => EYES_ANGRY,
    }
}

/// A layer that's an expression becomes `usual` on a version without expressions.
const fn on(version: &Version, layer: usize, usual: usize) -> usize {
    if version.extras || layer < EXPRESSIONS_FROM {
        layer
    } else {
        usual
    }
}

/// Her pose, as a number: 0 is the gesture her body slot has, and the rest are in the
/// order of the pose slots, which only some versions have.
pub const fn pose_number(pose: Pose) -> usize {
    match pose {
        Pose::Gesture => 0,
        Pose::Pointing => 1,
        Pose::JoinedHands => 2,
        Pose::RelaxedHands => 3,
    }
}

/// The slot of her body in a pose, which is her usual one on a version without poses.
fn body(version: &Version, pose: usize) -> usize {
    if pose == 0 || !version.poses {
        version.slots
    } else {
        version.slots + assets::POSES + pose - 1
    }
}

/// How she looks: which mouth, which eyes, and whether she has her glasses and ears on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Face {
    pub mouth: usize,
    pub eyes: usize,
    pub glasses: bool,
    pub ears: bool,
}

/// Her usual face.
pub const RESTING: Face = Face { mouth: MOUTH_OPEN, eyes: EYES_OPEN, glasses: false, ears: false };

fn draw(framebuffer: &Framebuffer, assets: &mut Assets, name: &str, slot: usize, left: isize, top: isize) {
    let drawn = assets.get(slot).map(|data| image::draw(framebuffer, left, top, data));
    if !matches!(drawn, Some(Ok(()))) {
        println!("Couldn't draw {name}.");
    }
}

/// Reads her body in a pose and every layer of a version that isn't in memory yet, which
/// can take over 100 ms from the card, so that drawing her afterwards is quick. Her other
/// poses wait until they're wanted.
pub fn load(assets: &mut Assets, version: &Version, pose: usize) {
    let _ = assets.get(body(version, pose));
    for slot in version.slots + 1..version.slots + assets::POSES {
        let _ = assets.get(slot);
    }
}

/// Draws her whole, in `pose`, at `at`.
pub fn draw_aki(framebuffer: &Framebuffer, assets: &mut Assets, version: &Version, pose: usize, face: Face, at: At) {
    draw(framebuffer, assets, "Aki", body(version, pose), at.0, at.1);
    draw_mouth(framebuffer, assets, version, face, at);
    draw_eyes(framebuffer, assets, version, face, at);
    if face.ears && version.extras {
        draw(framebuffer, assets, "Aki's ears", version.slots + assets::EARS, at.0 + EARS_LEFT, at.1 + EARS_TOP);
    }
}

pub fn draw_mouth(framebuffer: &Framebuffer, assets: &mut Assets, version: &Version, face: Face, at: At) {
    let mouth = on(version, face.mouth, MOUTH_OPEN);
    draw(framebuffer, assets, "Aki's mouth", version.slots + assets::MOUTHS + mouth, at.0 + version.mouth_left, at.1 + version.mouth_top);
}

pub fn draw_eyes(framebuffer: &Framebuffer, assets: &mut Assets, version: &Version, face: Face, at: At) {
    let eyes = on(version, face.eyes, EYES_OPEN) + if face.glasses { EYES_WITH_GLASSES } else { 0 };
    draw(framebuffer, assets, "Aki's eyes", version.slots + assets::EYES + eyes, at.0 + version.eyes_left, at.1 + version.eyes_top);
}

/// The columns of a box `width` wide that it leaves behind moving from `from` to `to`, its
/// left edge, in `top` to `bottom`.
fn left_behind(from: isize, to: isize, width: isize, top: isize, bottom: isize) -> Area {
    let (left, right) = if to > from { (from, to.min(from + width)) } else { ((to + width).max(from), from + width) };
    Area { left, top, right, bottom }
}

/// Draws her at `to`, having been drawn at `from`, a pair, at the same height, erasing what she
/// leaves behind, but never in `except`, which something else draws. Inside her picture,
/// her see-through pixels are blanked as she's drawn, and the strip she's left beside it
/// is blanked first, so nothing is blank for a moment where she still is.
pub fn draw_moved(framebuffer: &Framebuffer, assets: &mut Assets, version: &Version, pose: usize, face: Face, (from, to): (At, At), except: Area) {
    let slot = body(version, pose);
    let Some((width, height)) = assets.get(slot).and_then(|data| image::size(data).ok()) else {
        println!("Couldn't draw Aki.");
        return;
    };
    let (width, height) = (width as isize, height as isize);
    left_behind(from.0, to.0, width, to.1, to.1 + height).fill_except(framebuffer, BLACK, except);
    // Above her picture, where only her ears reach.
    let (ears_top, ears_bottom) = (to.1 + EARS_TOP, to.1);
    left_behind(from.0 + EARS_LEFT, to.0 + EARS_LEFT, EARS_WIDTH, ears_top, ears_bottom).fill_except(framebuffer, BLACK, except);
    let whole = Area { left: isize::MIN, top: isize::MIN, right: isize::MAX, bottom: isize::MAX };
    let blanking = Blanking { color: BLACK, within: whole, except };
    let drawn = assets.get(slot).map(|data| image::draw_blanking(framebuffer, to.0, to.1, data, blanking));
    if !matches!(drawn, Some(Ok(()))) {
        println!("Couldn't draw Aki.");
    }
    draw_mouth(framebuffer, assets, version, face, to);
    draw_eyes(framebuffer, assets, version, face, to);
    if face.ears && version.extras {
        let above = Blanking { color: BLACK, within: Area { top: ears_top, bottom: ears_bottom, ..whole }, except };
        let drawn = assets.get(version.slots + assets::EARS).map(|data| image::draw_blanking(framebuffer, to.0 + EARS_LEFT, ears_top, data, above));
        if !matches!(drawn, Some(Ok(()))) {
            println!("Couldn't draw Aki's ears.");
        }
    }
}

/// Puts her ears on or takes them off. Off, their box is blanked and she's drawn again, as
/// they reach past her, where nothing else would cover them.
pub fn change_ears(framebuffer: &Framebuffer, assets: &mut Assets, version: &Version, pose: usize, face: Face, at: At) {
    if !version.extras {
        return;
    }
    if face.ears {
        draw(framebuffer, assets, "Aki's ears", version.slots + assets::EARS, at.0 + EARS_LEFT, at.1 + EARS_TOP);
    } else {
        fill(framebuffer, at.0 + EARS_LEFT, at.1 + EARS_TOP, EARS_WIDTH, EARS_HEIGHT);
        draw_aki(framebuffer, assets, version, pose, face, at);
    }
}

/// Blanks a box, leaving out any of it off the screen to the left or above.
pub fn fill(framebuffer: &Framebuffer, left: isize, top: isize, width: isize, height: isize) {
    let (right, bottom) = (left + width, top + height);
    let (left, top) = (left.max(0), top.max(0));
    if right > left && bottom > top {
        framebuffer.fill_rect(left as usize, top as usize, (right - left) as usize, (bottom - top) as usize, BLACK);
    }
}
