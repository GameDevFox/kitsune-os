//! The Menu: Aki on the right as host, the items down the left, and a small fox emblem
//! pointing at the highlighted one, as "The screen: scenes" in `docs/vision.md` describes.
//! Up and Down move, Enter picks, and Escape goes back to the Title screen. It opens on the
//! item last chosen, kept outside it, as scenes are shown afresh each time. Each item gives
//! her an expression and a line in a speech bubble, which she says, her mouth moving.
//! Items not built yet are dimmed, and she says so.

use core::sync::atomic::{AtomicUsize, Ordering};

use actions::codes::{Codes, Offers, BUTTONS};
use actions::device::ByDevice;
use protocol::{Command, Eyes, Mouth};

use super::bubble::{self, Drawn};
use super::button_pictures::{self, Shade};
use super::{Next, Which};
use crate::assets::{self, Assets};
use crate::input;
use crate::pictures::{self, Pictures};
use crate::video::{Color, Framebuffer, BLACK};
use crate::{aki, board, console, image, text, watchdog};
use super::about::same;

/// What this scene is for, in the system button's panel: see "Teaching it, and help where
/// you are" in `docs/vision.md`.
pub const ABOUT: ByDevice<&[u8]> = same(b"The main menu. Levels are a good place to begin.");

const ITEM_SCALE: usize = 2;
const ITEM_LEFT: usize = 240;
/// Apart by more than the pointer is tall, so it never covers a neighbour, and close
/// enough for all eight to fit the screen.
const ITEM_SPACING: usize = 130;
/// The pointer's size, `logo.png`'s at a quarter, for centring it on an item.
const POINTER_WIDTH: usize = 42;
const POINTER_HEIGHT: usize = 64;
/// Between the pointer's right edge and the item's text.
const POINTER_GAP: usize = 36;
const POINTER_LEFT: usize = ITEM_LEFT - POINTER_GAP - POINTER_WIDTH;
/// Each item's code, in select mode, centred where the pointer goes, which hides meanwhile.
const CODE_LEFT: usize = POINTER_LEFT + POINTER_WIDTH / 2 - button_pictures::PIXELS / 2;
const ITEM_COLOR: Color = 0xFFE0_E0E0;
const CHOSEN_COLOR: Color = 0xFFFB_923C;
const SOON_COLOR: Color = 0xFF5A_5A5A;
/// The bubble sits left of Aki's face, centred on her mouth's height. Its tail's point
/// stops short of her hair, which starts about x 1425 at that height, as clearing the
/// bubble blanks its whole box, tail included.
const BUBBLE_RIGHT: usize = 1370;
const BUBBLE_MIDDLE: usize = 200;
/// How long she talks for each character of a line.
const TALK_MICROSECONDS_PER_CHARACTER: u32 = 45_000;
/// How long she says goodbye before a restart.
const GOODBYE_MICROSECONDS: u32 = 1_500_000;

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Go(Which),
    Restart,
    /// Not built yet: dimmed, and she apologises. Every item is built for now, but the
    /// next one added may not be.
    #[allow(dead_code)]
    Soon,
}

struct Item {
    name: &'static [u8],
    action: Action,
    eyes: Eyes,
    mouth: Mouth,
    line: &'static [&'static [u8]],
}

const ITEMS: [Item; 8] = [
    Item {
        name: b"Levels",
        action: Action::Go(Which::Worlds),
        eyes: Eyes::Happy,
        mouth: Mouth::LargeSmile,
        line: &[b"Levels! I'll set you a puzzle,", b"and you write the program."],
    },
    Item {
        name: b"Assembly editor",
        action: Action::Go(Which::Programs),
        eyes: Eyes::Sparkle,
        mouth: Mouth::Smile,
        line: &[b"The assembly editor! Build real", b"ARM instructions, bit by bit."],
    },
    Item {
        name: b"Word editor",
        action: Action::Go(Which::Documents),
        eyes: Eyes::Happy,
        mouth: Mouth::Smile,
        line: &[b"The word editor! Write anything,", b"a word at a time."],
    },
    Item {
        name: b"Memory viewer",
        action: Action::Go(Which::Kernel),
        eyes: Eyes::Sparkle,
        mouth: Mouth::Grin,
        line: &[b"My own memory, byte by byte! You can", b"look, but no touching."],
    },
    Item {
        name: b"Playground",
        action: Action::Go(Which::Playground),
        eyes: Eyes::Happy,
        mouth: Mouth::LargeSmile,
        line: &[b"The Playground: me, the turning", b"logo, cubes and sounds to play with."],
    },
    Item {
        name: b"Console",
        action: Action::Go(Which::Console),
        eyes: Eyes::Open,
        mouth: Mouth::Smile,
        line: &[b"The console: everything the kernel", b"says, and you can type to it."],
    },
    Item {
        name: b"Checks",
        action: Action::Go(Which::Checks),
        eyes: Eyes::Open,
        mouth: Mouth::Grin,
        line: &[b"The checks try out the hardware,", b"in the console."],
    },
    Item {
        name: b"Restart",
        action: Action::Restart,
        eyes: Eyes::Embarrassed,
        mouth: Mouth::Pout,
        line: &[b"Restart the Pi? I'll be right back!"],
    },
];

/// Every item has a code on the left trigger.
pub const OFFERS: Offers = Offers { left: Codes::One(ITEMS.len()), ..Offers::NONE };
const _: () = assert!(ITEMS.len() <= BUTTONS.len());

const WELCOME: ByDevice<&[&[u8]]> = ByDevice {
    controller: &[b"Welcome! What shall we do?", b"{Up}{Down} choose, {A} picks.", b"Or hold {LT}."],
    keyboard: &[b"Welcome! What shall we do?", b"Up and Down choose, Enter picks."],
};
const NOT_YET: &[&[u8]] = &[b"Sorry, that one isn't built yet!"];
const GOODBYE: &[&[u8]] = &[b"See you soon!"];

pub struct Menu {
    chosen: usize,
    pictures: Pictures,
    bubble: Option<Drawn>,
    /// Whether the bubble holds her welcome, which says what to press.
    welcoming: bool,
    /// Whether the items' codes are showing, in place of the pointer.
    codes_shown: bool,
    /// Until when she's talking.
    talking_until: u32,
    /// When to restart, once she's said goodbye.
    restart_at: Option<u32>,
}

fn item_top(index: usize, screen_height: usize) -> usize {
    let block = (ITEMS.len() - 1) * ITEM_SPACING + text::height(ITEM_SCALE);
    screen_height.saturating_sub(block) / 2 + index * ITEM_SPACING
}

/// The top of something `height` tall, centred beside an item's text.
fn beside_top(index: usize, height: usize, screen_height: usize) -> usize {
    (item_top(index, screen_height) + text::height(ITEM_SCALE) / 2).saturating_sub(height / 2)
}

/// Whether the timer has reached `at`. Its count wraps around, so a time is reached once
/// it's less than half the count behind.
fn reached(at: u32) -> bool {
    board::microseconds().wrapping_sub(at) < u32::MAX / 2
}

/// The number of characters in a line, to time her talking.
fn characters(lines: &[&[u8]]) -> u32 {
    lines.iter().map(|line| line.len() as u32).sum()
}

/// The item last chosen, kept while the Menu isn't showing, or `NONE_CHOSEN` before it
/// first is.
static LAST_CHOSEN: AtomicUsize = AtomicUsize::new(NONE_CHOSEN);
const NONE_CHOSEN: usize = usize::MAX;
/// The item chosen after a boot: the assembly editor, the user's choice on 2026-12-09,
/// below Levels.
const FIRST_CHOSEN: usize = 1;

impl Menu {
    pub fn show(framebuffer: &Framebuffer, assets: &mut Option<Assets>) -> Self {
        framebuffer.fill(BLACK);
        if let Some(images) = assets.as_mut() {
            pictures::draw_host(framebuffer, images);
        }
        let chosen = Some(LAST_CHOSEN.load(Ordering::Relaxed)).filter(|&index| index < ITEMS.len()).unwrap_or(FIRST_CHOSEN);
        let mut menu = Self { chosen, pictures: Pictures::new(assets.is_some(), aki::HOME), bubble: None, welcoming: false, codes_shown: false, talking_until: 0, restart_at: None };
        for index in 0..ITEMS.len() {
            menu.draw_item(framebuffer, index);
        }
        menu.draw_pointer(framebuffer, assets);
        menu.say(framebuffer, WELCOME.get(input::device()));
        menu.welcoming = true;
        menu
    }

    /// Her welcome now names the other device's button. Only the words change, as she's
    /// already said it.
    pub fn change_device(&mut self, framebuffer: &Framebuffer) {
        if self.welcoming {
            self.fill_bubble(framebuffer, WELCOME.get(input::device()));
        }
    }

    fn draw_item(&self, framebuffer: &Framebuffer, index: usize) {
        let item = &ITEMS[index];
        let color = match (index == self.chosen, item.action) {
            (true, _) => CHOSEN_COLOR,
            (false, Action::Soon) => SOON_COLOR,
            (false, _) => ITEM_COLOR,
        };
        text::draw_scaled(framebuffer, ITEM_LEFT, item_top(index, framebuffer.height), ITEM_SCALE, item.name, color);
    }

    fn pointer_top(&self, framebuffer: &Framebuffer) -> usize {
        beside_top(self.chosen, POINTER_HEIGHT, framebuffer.height)
    }

    /// Shows every item's code in place of the pointer, or the pointer again.
    fn show_codes(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, shown: bool) {
        self.clear_pointer(framebuffer);
        self.codes_shown = shown;
        for (index, &button) in BUTTONS.iter().enumerate().take(ITEMS.len()) {
            let top = beside_top(index, button_pictures::PIXELS, framebuffer.height);
            if shown {
                button_pictures::draw(framebuffer, CODE_LEFT, top, button, Shade::Full);
            } else {
                button_pictures::clear(framebuffer, CODE_LEFT, top, BLACK);
            }
        }
        self.draw_pointer(framebuffer, assets);
    }

    /// An item's code was pressed: it's chosen and picked at once, but for Restart, which is
    /// only chosen, so one wrong button can't do it.
    fn trigger(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, index: usize) -> Next {
        let Some(item) = ITEMS.get(index) else { return Next::Stay };
        self.choose(framebuffer, assets, index);
        if item.action == Action::Restart { Next::Stay } else { self.pick(framebuffer, assets) }
    }

    fn clear_pointer(&self, framebuffer: &Framebuffer) {
        if !self.codes_shown {
            framebuffer.fill_rect(POINTER_LEFT, self.pointer_top(framebuffer), POINTER_WIDTH, POINTER_HEIGHT, BLACK);
        }
    }

    fn draw_pointer(&self, framebuffer: &Framebuffer, assets: &mut Option<Assets>) {
        if self.codes_shown {
            return;
        }
        let Some(data) = assets.as_mut().and_then(|images| images.get(assets::POINTER)) else { return };
        if image::draw(framebuffer, POINTER_LEFT as isize, self.pointer_top(framebuffer) as isize, data).is_err() {
            println!("Menu: couldn't draw the pointer.");
        }
    }

    /// Puts `lines` in her bubble, in place of what was there, and has her say them.
    fn say(&mut self, framebuffer: &Framebuffer, lines: &[&[u8]]) {
        self.fill_bubble(framebuffer, lines);
        self.welcoming = false;
        self.talking_until = board::microseconds().wrapping_add(characters(lines) * TALK_MICROSECONDS_PER_CHARACTER);
    }

    fn fill_bubble(&mut self, framebuffer: &Framebuffer, lines: &[&[u8]]) {
        if let Some(drawn) = self.bubble.take() {
            bubble::clear(framebuffer, drawn);
        }
        self.bubble = Some(bubble::draw(framebuffer, BUBBLE_RIGHT, BUBBLE_MIDDLE, lines));
    }

    fn face(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, eyes: Eyes, mouth: Mouth) {
        self.pictures.handle(framebuffer, assets, Command::Eyes(eyes));
        self.pictures.handle(framebuffer, assets, Command::Mouth(mouth));
    }

    fn choose(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, index: usize) {
        let before = self.chosen;
        self.clear_pointer(framebuffer);
        self.chosen = index;
        LAST_CHOSEN.store(index, Ordering::Relaxed);
        self.draw_item(framebuffer, before);
        self.draw_item(framebuffer, index);
        self.draw_pointer(framebuffer, assets);
        let item = &ITEMS[index];
        self.face(framebuffer, assets, item.eyes, item.mouth);
        self.say(framebuffer, item.line);
    }

    fn pick(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>) -> Next {
        match ITEMS[self.chosen].action {
            Action::Go(which) => return Next::Push(which),
            Action::Soon => {
                self.face(framebuffer, assets, Eyes::Embarrassed, Mouth::Pout);
                self.say(framebuffer, NOT_YET);
            }
            Action::Restart => {
                self.face(framebuffer, assets, Eyes::Happy, Mouth::Smile);
                self.say(framebuffer, GOODBYE);
                self.restart_at = Some(board::microseconds().wrapping_add(GOODBYE_MICROSECONDS));
            }
        }
        Next::Stay
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, actions: &[input::Action]) -> Next {
        // The mouse isn't used here yet, and shouldn't make the cursor jump later.
        let _ = console::take_mouse();
        if let Some(at) = self.restart_at {
            if reached(at) {
                println!("Menu: restarting.");
                watchdog::reboot(false);
            }
        }
        for action in actions {
            let next = match *action {
                input::Action::Up => {
                    self.choose(framebuffer, assets, (self.chosen + ITEMS.len() - 1) % ITEMS.len());
                    Next::Stay
                }
                input::Action::Down => {
                    self.choose(framebuffer, assets, (self.chosen + 1) % ITEMS.len());
                    Next::Stay
                }
                input::Action::Confirm => self.pick(framebuffer, assets),
                input::Action::Trigger(index) => self.trigger(framebuffer, assets, usize::from(index)),
                _ => Next::Stay,
            };
            if next != Next::Stay {
                return next;
            }
        }
        let selecting = input::codes().is_some();
        if selecting != self.codes_shown {
            self.show_codes(framebuffer, assets, selecting);
        }
        let talking = !reached(self.talking_until);
        self.pictures.animate(framebuffer, assets, talking);
        Next::Stay
    }

    /// A page command goes on to the Playground and takes effect there, as at the Title
    /// scene, so the page's keys work from anywhere.
    pub fn command(&self) -> Next {
        Next::Push(Which::Playground)
    }
}
