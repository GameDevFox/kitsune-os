//! A level done by hand, from `levels::HandsOn`: Aki introduces it, then the register
//! explorer shows the GPIO's registers, virtual, as Den's are, with the LED passed on to the
//! real one. The D-pad or arrows move between bits, and A or Enter flips one, written at
//! once. Once the GPIO's as the level wants, she says so, and it's passed.

use actions::codes::Offers;
use actions::device::ByDevice;
use den::gpio::{Gpio, Led};
use levels::HandsOn;
use protocol::{Eyes, Mouth};
use registers::explorer::{Explorer, Move};
use registers::gpio::GPIO;

use super::talk::{self, Talk};
use super::{progress, Next};
use crate::assets::Assets;
use crate::input::{self, Action};
use crate::scene::{explorer_view, hint};
use crate::text;
use crate::video::{Color, Framebuffer, BLACK};

const EXPLORING: ByDevice<&[u8]> = ByDevice { controller: b"{Up}{Down}{Left}{Right} move   {A} flips the bit   {B} back", keyboard: b"Arrows move   Enter flips the bit   Backspace back" };
const DONE: ByDevice<&[u8]> = ByDevice { controller: b"{A} back to the levels   {B} keep going", keyboard: b"Enter back to the levels   Backspace keeps going" };
const LEVEL_PREFIX: &[u8] = b"Level: ";

const LEFT: usize = 40;
const TITLE_TOP: usize = 30;
const GOAL_TOP: usize = 70;
const CELL_WIDTH: usize = 16;
/// The LED as the program left it, top right: a lit square or a dark one.
const LED_LABEL: &[u8] = b"LED";
const LED_LEFT: usize = 1700;
const LED_SIZE: usize = 30;
const LED_GAP: usize = 16;
const LIT: Color = 0xFF22_DD55;
const UNLIT: Color = 0xFF30_3030;
const HELP_LEFT: usize = 16;
const HELP_TOP: usize = 1050;
const HELP_HEIGHT: usize = 30;
const HELP_BACKGROUND: Color = 0xFF20_2020;
const TEXT_COLOR: Color = 0xFFE0_E0E0;
const ACCENT: Color = 0xFFFB_923C;

enum Stage {
    Introducing(Talk, usize),
    Exploring,
    /// Done, with her saying so.
    Done(Talk),
}

pub struct HandsScene {
    place: usize,
    hands: &'static HandsOn,
    stage: Stage,
    explorer: Explorer,
    gpio: Gpio,
}

impl HandsScene {
    pub fn show(framebuffer: &Framebuffer, assets: &mut Option<Assets>, place: usize, hands: &'static HandsOn) -> Self {
        let talk = Talk::show(framebuffer, assets, talk::introducing(hands.lines, 0));
        Self { place, hands, stage: Stage::Introducing(talk, 0), explorer: Explorer::new(hands.registers), gpio: Gpio::new() }
    }

    fn draw(&self, framebuffer: &Framebuffer) {
        framebuffer.fill(BLACK);
        text::draw_scaled(framebuffer, LEFT, TITLE_TOP, 1, LEVEL_PREFIX, ACCENT);
        text::draw_scaled(framebuffer, LEFT + LEVEL_PREFIX.len() * CELL_WIDTH, TITLE_TOP, 1, self.hands.title.as_bytes(), ACCENT);
        text::draw_scaled(framebuffer, LEFT, GOAL_TOP, 1, self.hands.goal.as_bytes(), TEXT_COLOR);
        text::draw_scaled(framebuffer, LED_LEFT, TITLE_TOP, 1, LED_LABEL, TEXT_COLOR);
        let square = LED_LEFT + LED_LABEL.len() * CELL_WIDTH + LED_GAP;
        framebuffer.fill_rect(square, TITLE_TOP, LED_SIZE, LED_SIZE, if self.gpio.led() { LIT } else { UNLIT });
        let gpio = self.gpio;
        explorer_view::draw(framebuffer, &self.explorer, GPIO.base, &|offset| gpio.read(offset));
        self.draw_help(framebuffer);
    }

    fn draw_help(&self, framebuffer: &Framebuffer) {
        framebuffer.fill_rect(0, HELP_TOP, framebuffer.width, HELP_HEIGHT, HELP_BACKGROUND);
        hint::draw(framebuffer, HELP_LEFT, HELP_TOP, EXPLORING.get(input::device()), TEXT_COLOR);
    }

    /// Flips the cursor's bit, writing the virtual GPIO at once, and passes the LED on.
    /// Whether that did what the level wants.
    fn flip(&mut self) -> bool {
        let register = self.explorer.register();
        let value = self.gpio.read(register.offset).unwrap_or(0);
        if let Some(write) = self.explorer.flip(value) {
            if let Some(Led::Lit(lit)) = self.gpio.write(write.offset, write.value) {
                crate::heartbeat::hold(Some(lit));
            }
        }
        (self.hands.passed)(&self.gpio)
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, actions: &[Action]) -> Next {
        for action in actions {
            match (&mut self.stage, action) {
                (Stage::Introducing(talk, line), Action::Confirm) if *line + 1 < self.hands.lines.len() => {
                    *line += 1;
                    talk.say(framebuffer, assets, talk::introducing(self.hands.lines, *line));
                }
                (Stage::Introducing(..), Action::Confirm) | (Stage::Done(_), Action::Back) => {
                    self.stage = Stage::Exploring;
                    self.draw(framebuffer);
                }
                (Stage::Exploring, Action::Up | Action::Down | Action::Left | Action::Right) => {
                    self.explorer.moved(match action {
                        Action::Up => Move::Up,
                        Action::Down => Move::Down,
                        Action::Left => Move::Left,
                        _ => Move::Right,
                    });
                    self.draw(framebuffer);
                }
                (Stage::Exploring, Action::Confirm) => {
                    if self.flip() {
                        progress::pass(self.place);
                        let said = talk::saying(self.hands.done.as_bytes(), Eyes::Sparkle, Mouth::Grin, DONE);
                        self.stage = Stage::Done(Talk::show(framebuffer, assets, said));
                        return Next::Stay;
                    }
                    self.draw(framebuffer);
                }
                (Stage::Done(_), Action::Confirm) | (_, Action::Back) => return Next::Pop,
                _ => {}
            }
        }
        if let Stage::Introducing(talk, _) | Stage::Done(talk) = &mut self.stage {
            talk.animate(framebuffer, assets);
        }
        Next::Stay
    }

    pub fn offers(&self) -> Offers {
        Offers::NONE
    }

    pub fn change_device(&mut self, framebuffer: &Framebuffer) {
        match &self.stage {
            Stage::Exploring => self.draw_help(framebuffer),
            Stage::Introducing(talk, _) | Stage::Done(talk) => talk.draw_help(framebuffer),
        }
    }
}
