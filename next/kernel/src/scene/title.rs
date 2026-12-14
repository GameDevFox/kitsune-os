//! The Title screen, on every boot: the fox emblem centred, "Kitsune OS" under it in the
//! console's font, pixel-doubled, and once loading is done, "Hold {View} or Esc to begin",
//! throbbing, in the middle of the space below, fading from black to white and back every
//! 2 s, the user's choice on 2026-12-08. Once the network has an address, the control page's
//! URL is shown at the bottom. Only the system button goes on, as it's the one thing
//! everyone must learn: holding it shows its panel, whose A goes home, to the Menu. See
//! "Teaching it, and help where you are" in `docs/vision.md`. The prompt names both
//! devices, the one exception to never doing so, as nobody has touched either yet. A page
//! command goes straight to the Playground and takes effect there, so tests that press one
//! work the same from a fresh boot. `main` draws the
//! splash before loading, as USB takes about 0.7 s, and the scene adds the prompt after.
//! The emblem turns as the Playground's logo does, but twice as fast, and only after
//! resting 4 s first, and between turns, the user's choices on 2026-12-08.

use super::button_pictures::Shade;
use super::{Next, Which};
use crate::assets::{self, Assets};
use crate::pictures::{LOGO_HEIGHT, LOGO_WIDTH};
use crate::spin::{Pace, Spinner, Start, EXTRA_ROWS, PLAYGROUND};
use crate::video::{Color, Framebuffer, BLACK};
use crate::{board, console, net, image, text, trig};
use editor::Text;
use actions::device::ByDevice;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = ByDevice { controller: b"Whenever you don't know what to do, hold {View}.", keyboard: b"Whenever you don't know what to do, hold Esc." };

pub(super) const TITLE: &[u8] = b"Kitsune OS";
const PROMPT: &[u8] = b"Hold {View} or Esc to begin";
/// The prompt's text without its picture, whose ink centres it.
const PROMPT_INK: &[u8] = b"Hold or Esc to begin";
const TITLE_SCALE: usize = 2;
const PROMPT_SCALE: usize = 1;
/// Between the emblem and the title.
const TITLE_GAP: usize = 48;
/// The kitsune's orange, as the console's continued-line marks and the page's headings.
const TITLE_COLOR: Color = 0xFFFB_923C;
/// One throb of the prompt, from white to black and back.
const THROB_MICROSECONDS: u64 = 2_000_000;
/// The brightest a colour channel goes.
const FULL: i64 = 0xFF;
const PERCENT: i64 = 100;
const OPAQUE: Color = 0xFF00_0000;
const ADDRESS_COLOR: Color = 0xFF80_8080;
/// The address line's distance from the bottom, in rows of text.
const ADDRESS_ROWS_UP: usize = 2;
/// "Server running at http://" and an address's 15 characters at most.
const ADDRESS_BYTES: usize = 48;
const ADDRESS_PREFIX: &str = "Server running at http://";
/// In the address's place until there is one, the user's wording, 2026-12-13.
const CONNECTING: &str = "Connecting to the network...";
/// Every character an address line can hold, to find where its ink goes before it's known.
const ADDRESS_CHARACTERS: &[u8] = b"Server running at http://0123456789.Connecting to the network...";
/// The emblem turns twice as fast as the Playground's logo, and rests 4 s, 240 frames.
const EMBLEM_PACE: Pace = Pace { turn_frames: PLAYGROUND.turn_frames / 2, rest_frames: 240 };
/// The emblem's size, `logo.png`'s, for when there are no images to read it from.
const EMBLEM_SIZE: (usize, usize) = (168, 256);

/// Where the prompt goes: its left, top, width and height.
#[derive(Clone, Copy)]
struct Area {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

pub struct Title {
    prompt: Area,
    /// When the scene was shown, which the throb counts from.
    shown_at: u32,
    /// The prompt's grey as last drawn, so a frame that wouldn't change it doesn't draw.
    prompt_level: Option<i64>,
    /// The network's status as the line at the bottom shows it, once drawn.
    status: Option<net::Status>,
    /// The emblem turning, if it was drawn, at the size the spinner turns.
    spinner: Option<Spinner>,
}

/// What `draw_splash` drew where: the emblem's top left, if it was drawn at the
/// Playground logo's size, and the prompt's place.
struct Splash {
    emblem: Option<(usize, usize)>,
    prompt: Area,
}

/// Draws the emblem and the title on a black screen, and returns where the prompt goes.
pub fn draw_splash(framebuffer: &Framebuffer, assets: &mut Option<Assets>) -> (usize, usize, usize, usize) {
    let Area { left, top, width, height } = splash(framebuffer, assets).prompt;
    // The network's still starting, so this says it's connecting, if there's a way to.
    draw_status(framebuffer, net::status());
    (left, top, width, height)
}

/// Where the address line's top goes, near the bottom of the screen.
fn address_top(framebuffer: &Framebuffer) -> usize {
    framebuffer.height.saturating_sub(ADDRESS_ROWS_UP * text::height(PROMPT_SCALE))
}

fn splash(framebuffer: &Framebuffer, assets: &mut Option<Assets>) -> Splash {
    framebuffer.fill(BLACK);
    let emblem = assets.as_mut().and_then(|images| images.get(assets::LOGO));
    let (emblem_width, emblem_height) = emblem.and_then(|data| image::size(data).ok()).unwrap_or(EMBLEM_SIZE);
    let (title_width, title_height) = (text::width(TITLE, TITLE_SCALE), text::height(TITLE_SCALE));
    let (screen_width, screen_height) = (framebuffer.width, framebuffer.height);
    let top = screen_height.saturating_sub(emblem_height + TITLE_GAP + title_height) / 2;
    let emblem_left = screen_width.saturating_sub(emblem_width) / 2;
    let drawn = emblem.is_some_and(|data| image::draw(framebuffer, emblem_left as isize, top as isize, data).is_ok());
    let turnable = drawn && (emblem_width, emblem_height) == (LOGO_WIDTH, LOGO_HEIGHT) && top >= EXTRA_ROWS;
    let title_top = top + emblem_height + TITLE_GAP;
    text::draw_scaled(framebuffer, screen_width.saturating_sub(title_width) / 2, title_top, TITLE_SCALE, TITLE, TITLE_COLOR);

    let (prompt_width, prompt_height) = (super::hint::width(PROMPT), text::height(PROMPT_SCALE));
    // Its ink centred between the title's and the address line's, the user's choice, so
    // the gaps are equal as seen, whatever the glyphs leave empty in their cells.
    let ink = |text, scale| text::ink_rows(text).map_or((0, text::height(1) - 1), |(first, last)| (first * scale, (last + 1) * scale));
    let title_ink_bottom = title_top + ink(TITLE, TITLE_SCALE).1;
    let address_ink_top = address_top(framebuffer) + ink(ADDRESS_CHARACTERS, PROMPT_SCALE).0;
    let (prompt_ink_top, prompt_ink_bottom) = ink(PROMPT_INK, PROMPT_SCALE);
    let gap = address_ink_top.saturating_sub(title_ink_bottom + prompt_ink_bottom - prompt_ink_top);
    let prompt_top = (title_ink_bottom + gap / 2).saturating_sub(prompt_ink_top);
    Splash {
        emblem: turnable.then_some((emblem_left, top)),
        prompt: Area { left: screen_width.saturating_sub(prompt_width) / 2, top: prompt_top, width: prompt_width, height: prompt_height },
    }
}

/// The line at the bottom: the control page's address, or that the network's connecting.
fn draw_status(framebuffer: &Framebuffer, status: net::Status) {
    let top = address_top(framebuffer);
    framebuffer.fill_rect(0, top, framebuffer.width, text::height(PROMPT_SCALE), BLACK);
    let mut line = Text::<ADDRESS_BYTES>::new();
    let _ = match status {
        net::Status::Connected([a, b, c, d]) => core::fmt::Write::write_fmt(&mut line, format_args!("{ADDRESS_PREFIX}{a}.{b}.{c}.{d}")),
        net::Status::Connecting => core::fmt::Write::write_str(&mut line, CONNECTING),
        net::Status::Offline => return,
    };
    let left = framebuffer.width.saturating_sub(text::width(line.as_bytes(), PROMPT_SCALE)) / 2;
    text::draw_scaled(framebuffer, left, top, PROMPT_SCALE, line.as_bytes(), ADDRESS_COLOR);
}

impl Title {
    pub fn show(framebuffer: &Framebuffer, assets: &mut Option<Assets>) -> Self {
        let Splash { emblem, prompt } = splash(framebuffer, assets);
        let spinner = emblem.map(|(left, top)| Spinner::capture(framebuffer, left, top, EMBLEM_PACE, Start::Resting));
        let mut title = Self { prompt, shown_at: board::microseconds(), prompt_level: None, status: None, spinner };
        title.draw_prompt(framebuffer);
        title.draw_address(framebuffer);
        title
    }

    /// Draws the prompt in the grey the throb has reached: white at the start of each one,
    /// easing to black half way, as a cosine does, and back. Text draws only its lit
    /// pixels, and they're the same ones each time, so drawing over it is enough.
    fn draw_prompt(&mut self, framebuffer: &Framebuffer) {
        let elapsed = u64::from(board::microseconds().wrapping_sub(self.shown_at)) % THROB_MICROSECONDS;
        let step = (elapsed * trig::STEPS as u64 / THROB_MICROSECONDS) as i64;
        let level = (trig::ONE + trig::cos(step)) * FULL / (2 * trig::ONE);
        if self.prompt_level == Some(level) {
            return;
        }
        self.prompt_level = Some(level);
        let grey = OPAQUE | (level << 16 | level << 8 | level) as Color;
        let Area { left, top, width, height } = self.prompt;
        // Its picture throbs too, and has edges that would build up drawn over themselves.
        framebuffer.fill_rect(left, top, width, height, BLACK);
        let shade = Shade::Percent((level * PERCENT / FULL) as u32);
        super::hint::draw_shaded(framebuffer, left, top, PROMPT, grey, shade);
    }

    /// Shows the control page's address at the bottom, once there is one, or that the
    /// network's connecting, and again if that changes.
    fn draw_address(&mut self, framebuffer: &Framebuffer) {
        let status = net::status();
        if Some(status) == self.status {
            return;
        }
        self.status = Some(status);
        draw_status(framebuffer, status);
    }

    /// Nothing the scene's given goes on: the system button's choices go past it.
    pub fn frame(&mut self, framebuffer: &Framebuffer) -> Next {
        // Moving the mouse isn't pressing a key, and shouldn't make the cursor jump later.
        let _ = console::take_mouse();
        self.draw_prompt(framebuffer);
        self.draw_address(framebuffer);
        if let Some(spinner) = self.spinner.as_mut() {
            spinner.step_and_draw(framebuffer);
        }
        Next::Stay
    }

    /// A page command counts as a key, and is passed on to the Playground.
    pub fn command(&self) -> Next {
        Next::Replace(Which::Playground)
    }
}
