//! Which pictures appear where, and the keys that change them.

use protocol::{Command, Eyes, Mouth, Pose, Switch, ALL_EYES, ALL_MOUTHS, ALL_POSES};

use crate::aki::{self, At, Face, Version, CENTERED, RESTING};
use crate::assets::{self, Assets};
use crate::board;
use crate::image::{self, Area};
use crate::spin::EXTRA_ROWS;
use crate::video::{Framebuffer, BLACK};

// Where things sit on the screen, in the Playground, where Aki stands in the middle. She's
// taller than the screen, so she's clipped. The logo hovers over her outstretched hand,
// whose palm is centered near 98 from her left with its top near y 430, and touches none
// of her pixels, so neither covers the other.
const LOGO_FROM_AKI: isize = 14;
pub const LOGO_LEFT: usize = (CENTERED.0 + LOGO_FROM_AKI) as usize;
pub const LOGO_TOP: usize = 144;
/// `logo.png`'s size, which `scripts/make-assets.py` keeps.
pub const LOGO_WIDTH: usize = 168;
pub const LOGO_HEIGHT: usize = 256;
pub const LOGO_CENTER_X: usize = LOGO_LEFT + LOGO_WIDTH / 2;
pub const LOGO_CENTER_Y: usize = LOGO_TOP + LOGO_HEIGHT / 2;
const MICROSECONDS_PER_MILLISECOND: u32 = 1000;

/// The version on screen at startup: the original, at full color.
const STARTUP_AKI: usize = 0;

/// The mouths talking goes through, over and over, and the eyes a blink does, at 10 a
/// second, both as in the Godot scene. She blinks every 5 s, as it does.
const TALKING: [usize; 4] = [aki::MOUTH_HALF_OPEN, aki::MOUTH_OPEN, aki::MOUTH_HALF_OPEN, aki::MOUTH_CLOSED];
const BLINK: [usize; 4] = [aki::EYES_HALF_OPEN, aki::EYES_CLOSED, aki::EYES_HALF_OPEN, aki::EYES_OPEN];
const FRAME_MICROSECONDS: u32 = 100_000;
const BLINK_EVERY_MICROSECONDS: u32 = 5_000_000;
/// How long a slide off or on takes, from wherever she is.
const SLIDE_MICROSECONDS: u32 = 700_000;
/// Steps of a slide's progress, as the kernel has no floating point.
const SLIDE_STEPS: i64 = 1000;

/// The logo's box, with the rows its turning reaches, where a cube can be too. Those draw
/// themselves there, so a slide leaves it alone, as `clear_aki` does.
const LOGO_AREA: Area = Area {
    left: LOGO_LEFT as isize,
    top: (LOGO_TOP - EXTRA_ROWS) as isize,
    right: (LOGO_LEFT + LOGO_WIDTH) as isize,
    bottom: (LOGO_TOP + LOGO_HEIGHT + EXTRA_ROWS) as isize,
};

/// Where a slide that began at `from` `elapsed` ago, towards `to`, has got to: easing in
/// and out, slow at each end and quickest midway, and at `to` once it's had its time.
fn slid(from: isize, to: isize, elapsed: u32) -> isize {
    let progress = i64::from(elapsed.min(SLIDE_MICROSECONDS)) * SLIDE_STEPS / i64::from(SLIDE_MICROSECONDS);
    // Smoothstep, 3p² - 2p³, scaled by SLIDE_STEPS³.
    let eased = progress * progress * (3 * SLIDE_STEPS - 2 * progress);
    from + ((to - from) as i64 * eased / (SLIDE_STEPS * SLIDE_STEPS * SLIDE_STEPS)) as isize
}

/// A slide under way: from where, to where, and since when, and how many frames it's
/// drawn, and the longest one took, for its report.
#[derive(Clone, Copy)]
struct Slide {
    from: isize,
    to: isize,
    since: u32,
    frames: u32,
    longest: u32,
}

/// Draws what the Playground starts with: the logo, and the startup version of Aki, in the
/// middle.
pub fn draw_startup(framebuffer: &Framebuffer, assets: &mut Assets) {
    let start = board::microseconds();
    let drawn = assets.get(assets::LOGO).map(|data| image::draw(framebuffer, LOGO_LEFT as isize, LOGO_TOP as isize, data));
    if !matches!(drawn, Some(Ok(()))) {
        println!("Couldn't draw the logo.");
    }
    aki::draw_aki(framebuffer, assets, &aki::VERSIONS[STARTUP_AKI], 0, RESTING, CENTERED);
    let elapsed = board::microseconds().wrapping_sub(start);
    println!("Images drawn in {} ms.", elapsed / MICROSECONDS_PER_MILLISECOND);
}

/// Draws Aki as she starts, without the logo, for a scene where she's host. `Pictures::new`
/// then animates her.
pub fn draw_host(framebuffer: &Framebuffer, assets: &mut Assets) {
    aki::draw_aki(framebuffer, assets, &aki::VERSIONS[STARTUP_AKI], 0, RESTING, aki::HOME);
}

/// Blanks the columns of Aki's picture standing at `left`, so none of a bigger version's
/// edges can be left around a smaller one. That takes in the logo's box, which her
/// pointing arm reaches into, so whatever draws there, the logo or a cube, draws again.
fn clear_aki(framebuffer: &Framebuffer, left: isize) {
    let left = left.max(0) as usize;
    let right = ((left as isize + aki::WIDTH) as usize).min(framebuffer.width);
    framebuffer.fill_rect(left, 0, right.saturating_sub(left), framebuffer.height, BLACK);
}

// The logo's box, with its reach, sits inside Aki's picture and the screen.
const _: () = assert!(CENTERED.0 as usize <= LOGO_LEFT && LOGO_LEFT + LOGO_WIDTH <= (CENTERED.0 + aki::WIDTH) as usize && LOGO_TOP >= EXTRA_ROWS);

/// A run through one of the sequences above: which frame of it, and when that began.
#[derive(Clone, Copy)]
struct Playing {
    frame: usize,
    since: u32,
}

/// What's been chosen for her, by commands, for showing and going on from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Chosen {
    pub glasses: bool,
    pub ears: bool,
    pub eyes: Eyes,
    pub mouth: Mouth,
    pub pose: Pose,
    /// Which of `aki::VERSIONS` is drawn, if any.
    pub version: Option<usize>,
}

/// What's on Aki's side of the screen, which keys change, and her face's movements.
pub struct Pictures {
    /// Which of `aki::VERSIONS` is drawn, if any, and where she is.
    version: Option<usize>,
    at: At,
    /// Her pose, as `aki::pose_number` numbers it.
    pose: usize,
    /// Her face as drawn, and as she rests: the mouth and eyes chosen, which talking and
    /// blinking come back to, and her glasses and ears.
    face: Face,
    rest: Face,
    talking: Option<Playing>,
    blinking: Option<Playing>,
    last_blink: u32,
    /// Where she stands when she's on the screen.
    home: At,
    /// Whether she's on the screen, or slid off it, or on her way to either.
    on_screen: bool,
    sliding: Option<Slide>,
}

impl Pictures {
    /// What `draw_startup` or `draw_host` left, if it drew anything, with her at `home`.
    pub fn new(drawn: bool, home: At) -> Self {
        let last_blink = board::microseconds();
        Self { version: drawn.then_some(STARTUP_AKI), at: home, home, pose: 0, face: RESTING, rest: RESTING, talking: None, blinking: None, last_blink, on_screen: true, sliding: None }
    }

    /// Whether she's on the screen, or on her way there, rather than slid off it.
    pub fn on_screen(&self) -> bool {
        self.on_screen
    }

    /// Whether she's sliding on or off.
    pub fn sliding(&self) -> bool {
        self.sliding.is_some()
    }

    pub fn chosen(&self) -> Chosen {
        Chosen {
            glasses: self.rest.glasses,
            ears: self.rest.ears,
            eyes: ALL_EYES.into_iter().find(|&eyes| aki::eyes_layer(eyes) == self.rest.eyes).unwrap_or(Eyes::Open),
            mouth: ALL_MOUTHS.into_iter().find(|&mouth| aki::mouth_layer(mouth) == self.rest.mouth).unwrap_or(Mouth::Open),
            pose: ALL_POSES.into_iter().find(|&pose| aki::pose_number(pose) == self.pose).unwrap_or(Pose::Gesture),
            version: self.version,
        }
    }

    /// Moves her face along: her mouth while `talking`, putting the chosen one back after,
    /// and a blink every so often, while her eyes are the open ones, as other expressions
    /// would look wrong blinking. Call it every frame.
    pub fn animate(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, talking: bool) {
        let now = board::microseconds();
        let mut face = self.face;
        match (talking, self.talking) {
            (false, None) => {}
            (false, Some(_)) => {
                self.talking = None;
                face.mouth = self.rest.mouth;
            }
            (true, Some(playing)) if now.wrapping_sub(playing.since) < FRAME_MICROSECONDS => {}
            (true, playing) => {
                let frame = playing.map_or(0, |playing| (playing.frame + 1) % TALKING.len());
                self.talking = Some(Playing { frame, since: now });
                face.mouth = TALKING[frame];
            }
        }
        match self.blinking {
            None if self.rest.eyes == aki::EYES_OPEN && now.wrapping_sub(self.last_blink) >= BLINK_EVERY_MICROSECONDS => {
                self.blinking = Some(Playing { frame: 0, since: now });
                face.eyes = BLINK[0];
            }
            Some(playing) if now.wrapping_sub(playing.since) >= FRAME_MICROSECONDS => {
                let frame = playing.frame + 1;
                if frame < BLINK.len() {
                    self.blinking = Some(Playing { frame, since: now });
                    face.eyes = BLINK[frame];
                } else {
                    self.blinking = None;
                    self.last_blink = now;
                }
            }
            _ => {}
        }
        match self.sliding {
            Some(slide) => self.slide(framebuffer, assets, face, slide, now),
            None => self.change_face(framebuffer, assets, face),
        }
    }

    /// Moves her along a slide, and draws her where she's got to with `face`.
    fn slide(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, face: Face, mut slide: Slide, now: u32) {
        let elapsed = now.wrapping_sub(slide.since);
        let to = (slid(slide.from, slide.to, elapsed), self.at.1);
        self.face = face;
        let from = core::mem::replace(&mut self.at, to);
        if let (Some(index), Some(assets)) = (self.version, assets.as_mut()) {
            aki::draw_moved(framebuffer, assets, &aki::VERSIONS[index], self.pose, face, (from, to), LOGO_AREA);
        }
        slide.frames += 1;
        slide.longest = slide.longest.max(board::microseconds().wrapping_sub(now));
        self.sliding = Some(slide);
        if elapsed >= SLIDE_MICROSECONDS {
            self.sliding = None;
            println!("Slide: {} frames, the longest drawn in {} ms.", slide.frames, slide.longest / MICROSECONDS_PER_MILLISECOND);
        }
    }

    /// Draws whichever of her layers differ between her face as it is and `face`.
    fn change_face(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, face: Face) {
        let old = core::mem::replace(&mut self.face, face);
        let (Some(index), Some(assets)) = (self.version, assets.as_mut()) else { return };
        let version: &Version = &aki::VERSIONS[index];
        if face.ears != old.ears {
            // Taking them off draws her whole, the rest of her face included.
            aki::change_ears(framebuffer, assets, version, self.pose, face, self.at);
            if !face.ears {
                return;
            }
        }
        if face.mouth != old.mouth {
            aki::draw_mouth(framebuffer, assets, version, face, self.at);
        }
        if face.eyes != old.eyes || face.glasses != old.glasses {
            aki::draw_eyes(framebuffer, assets, version, face, self.at);
        }
    }

    /// Uses `images`, a whole region of them, in place of the ones there were, and redraws
    /// Aki from them as she starts. Returns false, changing nothing, if they aren't images.
    /// The logo stays as it was, as its turning works from what was first drawn.
    pub fn use_images(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, images: &[u8]) -> bool {
        let used = crate::assets::use_new(assets, images);
        if used {
            self.show(framebuffer, assets, STARTUP_AKI);
        }
        used
    }

    /// Clears the screen, draws a version of Aki in place of what's there, or changes her
    /// face: glasses, ears, eyes or mouth, in whichever version. Other commands, and versions that don't
    /// exist, do nothing. Serial input isn't read during this, so anything sent while
    /// reading or drawing beyond what the UART holds is lost.
    pub fn handle(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, command: Command) {
        match command {
            Command::Clear => {
                framebuffer.fill(BLACK);
                self.version = None;
            }
            Command::Glasses(switch) => {
                let glasses = match switch {
                    Switch::Off => false,
                    Switch::On => true,
                    Switch::Toggle => !self.face.glasses,
                };
                self.rest.glasses = glasses;
                self.change_face(framebuffer, assets, Face { glasses, ..self.face });
            }
            Command::Ears(switch) => {
                let ears = match switch {
                    Switch::Off => false,
                    Switch::On => true,
                    Switch::Toggle => !self.face.ears,
                };
                self.rest.ears = ears;
                self.change_face(framebuffer, assets, Face { ears, ..self.face });
            }
            Command::Eyes(eyes) => {
                self.rest.eyes = aki::eyes_layer(eyes);
                // A blink under way would end in the eyes she had.
                self.blinking = None;
                self.last_blink = board::microseconds();
                self.change_face(framebuffer, assets, Face { eyes: self.rest.eyes, ..self.face });
            }
            Command::Mouth(mouth) => {
                self.rest.mouth = aki::mouth_layer(mouth);
                // While she talks, the new mouth waits until she's done.
                if self.talking.is_none() {
                    self.change_face(framebuffer, assets, Face { mouth: self.rest.mouth, ..self.face });
                }
            }
            Command::ShowAki { version } if usize::from(version) < aki::VERSIONS.len() => {
                self.show(framebuffer, assets, usize::from(version));
            }
            Command::Slide(switch) => {
                let on_screen = match switch {
                    Switch::Off => false,
                    Switch::On => true,
                    Switch::Toggle => !self.on_screen,
                };
                if on_screen != self.on_screen {
                    self.on_screen = on_screen;
                    let to = if on_screen { self.home.0 } else { framebuffer.width as isize };
                    self.sliding = Some(Slide { from: self.at.0, to, since: board::microseconds(), frames: 0, longest: 0 });
                }
            }
            Command::Pose(pose) => {
                self.pose = aki::pose_number(pose);
                if let Some(index) = self.version {
                    self.show(framebuffer, assets, index);
                }
            }
            _ => {}
        }
    }

    /// Draws one version of Aki in place of whatever's on her side, the logo's box included.
    fn show(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, index: usize) {
        let Some(assets) = assets else { return };
        let version = &aki::VERSIONS[index];
        // Read first, which can take over 100 ms from the card, so the blank is brief.
        aki::load(assets, version, self.pose);
        clear_aki(framebuffer, self.at.0);
        aki::draw_aki(framebuffer, assets, version, self.pose, self.face, self.at);
        self.version = Some(index);
    }
}
