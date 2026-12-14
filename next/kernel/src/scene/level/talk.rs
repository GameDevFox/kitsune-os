//! Aki, on the whole screen, saying something about the level in her bubble: a line of its
//! introduction, or her verdict on a check. The keys that work are on the bottom line.

use core::fmt::Write;

use actions::device::ByDevice;
use editor::Text;
use levels::memory::CaseMemory;
use levels::{Check, Level, Line, Verdict};
use protocol::{Command, Eyes, Mouth};
use text_layout::wrap::wrap;

use crate::assets::Assets;
use crate::pictures::{self, Pictures};
use crate::scene::bubble::{self, Drawn};
use crate::video::{Color, Framebuffer, BLACK};
use crate::{aki, board, input, text};

/// Her bubble's right edge, beside her, and its middle, lower for more lines, so the top
/// stays on the screen.
const BUBBLE_RIGHT: usize = 1370;
const BUBBLE_MIDDLE: usize = 200;
const BUBBLE_TOP_MARGIN: usize = 80;
/// Her bubble's width, in characters.
const COLUMNS: usize = 48;
const MOST_LINES: usize = 16;
const MOST_BYTES: usize = 768;
const TALK_MICROSECONDS_PER_CHARACTER: u32 = 45_000;
/// She stops moving her mouth by then, however long it is.
const MOST_TALK_MICROSECONDS: u32 = 4_000_000;
const HELP_LEFT: usize = 16;
const HELP_TOP: usize = 1050;
const HELP_HEIGHT: usize = 30;
const HELP_BACKGROUND: Color = 0xFF20_2020;
const HELP_COLOR: Color = 0xFFE0_E0E0;
/// Between the cases she describes and her hint.
const PARAGRAPH: &str = "\n\n";

const NEXT_LINE: ByDevice<&[u8]> = ByDevice { controller: b"{A} next   {B} back", keyboard: b"Enter next   Backspace back" };
const LAST_LINE: ByDevice<&[u8]> = ByDevice { controller: b"{A} let's start   {B} back", keyboard: b"Enter let's start   Backspace back" };
const PASSED: ByDevice<&[u8]> = ByDevice { controller: b"{A} back to the levels   {B} back to the program", keyboard: b"Enter back to the levels   Backspace back to the program" };
const EXPLAINED: ByDevice<&[u8]> = ByDevice { controller: b"{A} or {B} back", keyboard: b"Enter or Backspace back" };
const BACK: ByDevice<&[u8]> = ByDevice { controller: b"{A} or {B} back to the program", keyboard: b"Enter or Backspace back to the program" };
const FAILED: ByDevice<&[u8]> = ByDevice { controller: b"{A} step through this case   {B} back to the program", keyboard: b"Enter step through this case   Backspace back to the program" };

/// What she says, how she looks saying it, and what can be pressed meanwhile.
pub struct Said {
    eyes: Eyes,
    mouth: Mouth,
    text: Text<MOST_BYTES>,
    help: ByDevice<&'static [u8]>,
    /// A failed case's memory, shown under her bubble, and how many of its bytes matter.
    memory: Option<(CaseMemory, usize)>,
}

/// The line at `place` of `level`'s introduction.
pub fn introduction(level: &Level, place: usize) -> Said {
    introducing(level.lines, place)
}

/// The line at `place` of an introduction of `lines`.
pub fn introducing(lines: &[Line], place: usize) -> Said {
    let help = if place + 1 < lines.len() { NEXT_LINE } else { LAST_LINE };
    line(&lines[place.min(lines.len() - 1)], help)
}

/// One of her lines, its pieces a line each, with `help` on the bottom line meanwhile.
pub fn line(line: &Line, help: ByDevice<&'static [u8]>) -> Said {
    let mut text = Text::new();
    for (index, piece) in line.text.iter().enumerate() {
        if index > 0 {
            text.push(b'\n');
        }
        piece.iter().for_each(|&byte| text.push(byte));
    }
    Said { eyes: line.eyes, mouth: line.mouth, text, help, memory: None }
}

/// `text`, looking as `eyes` and `mouth` say, with `help` on the bottom line meanwhile.
pub fn saying(text: &[u8], eyes: Eyes, mouth: Mouth, help: ByDevice<&'static [u8]>) -> Said {
    let mut said = Text::new();
    text.iter().for_each(|&byte| said.push(byte));
    Said { eyes, mouth, text: said, help, memory: None }
}

/// Her explanation of a scene, `text`.
pub fn explaining(text: &[u8]) -> Said {
    saying(text, Eyes::Open, Mouth::Smile, EXPLAINED)
}

/// Her verdict on `check`: well done, or the first failure and her hint.
pub fn verdict(check: &Check) -> Said {
    let mut text = Text::new();
    let (cases, _) = check.progress();
    match check.verdict() {
        Some(Verdict::Failed { shown, pitfall }) => {
            if let Some(case) = check.result(shown) {
                let _ = levels::describe(check.level(), case, &mut text);
            }
            let (eyes, mouth) = match pitfall {
                Some(pitfall) => {
                    let _ = text.write_str(PARAGRAPH).and_then(|()| (pitfall.says)(&check.results(), &mut text));
                    (pitfall.eyes, pitfall.mouth)
                }
                // Stepping can't show threads yet.
                None if check.level().threads > 1 => {
                    let _ = text.write_str(PARAGRAPH).and_then(|()| text.write_str("Look at which bytes came out wrong, and think how the threads took turns there."));
                    (Eyes::Open, Mouth::Smile)
                }
                None => {
                    let _ = text.write_str(PARAGRAPH).and_then(|()| text.write_str("Let's step through it and see what happens."));
                    (Eyes::Open, Mouth::Smile)
                }
            };
            let memory = check.result(shown).and_then(|case| Some((case.memory?, (check.level().memory?.shown)(&case.inputs))));
            // Stepping through can't show threads yet, so A goes back too.
            let help = if check.level().threads > 1 { BACK } else { FAILED };
            Said { eyes, mouth, text, help, memory }
        }
        Some(Verdict::TooManyRows { rows, most }) => {
            let _ = write!(text, "Your program has {rows} rows, but this level allows at most {most}. Is there code you've written more than once? Write it once, as a helper, and call it with bl.");
            Said { eyes: Eyes::Open, mouth: Mouth::Pout, text, help: BACK, memory: None }
        }
        _ => {
            let _ = write!(text, "You did it! All {cases} cases passed.");
            Said { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text, help: PASSED, memory: None }
        }
    }
}

pub struct Talk {
    pictures: Pictures,
    bubble: Option<Drawn>,
    talking_until: u32,
    help: ByDevice<&'static [u8]>,
}

impl Talk {
    /// Nothing, drawn nowhere, to stand in while a stage is replaced.
    pub fn none() -> Self {
        Self { pictures: Pictures::new(false, aki::HOME), bubble: None, talking_until: 0, help: NEXT_LINE }
    }

    pub fn show(framebuffer: &Framebuffer, assets: &mut Option<Assets>, said: Said) -> Self {
        framebuffer.fill(BLACK);
        if let Some(images) = assets.as_mut() {
            pictures::draw_host(framebuffer, images);
        }
        let mut talk = Self { pictures: Pictures::new(assets.is_some(), aki::HOME), bubble: None, talking_until: 0, help: said.help };
        talk.say(framebuffer, assets, said);
        talk
    }

    /// Puts `said` in her bubble, in place of what was there.
    pub fn say(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, said: Said) {
        self.pictures.handle(framebuffer, assets, Command::Eyes(said.eyes));
        self.pictures.handle(framebuffer, assets, Command::Mouth(said.mouth));
        if let Some(drawn) = self.bubble.take() {
            bubble::clear(framebuffer, drawn);
        }
        let mut lines: [&[u8]; MOST_LINES] = [b""; MOST_LINES];
        let mut count = 0;
        for (slot, line) in lines.iter_mut().zip(wrap(said.text.as_bytes(), COLUMNS)) {
            *slot = line;
            count += 1;
        }
        let middle = BUBBLE_MIDDLE.max(count * text::height(1) / 2 + BUBBLE_TOP_MARGIN);
        let drawn = bubble::draw(framebuffer, BUBBLE_RIGHT, middle, &lines[..count]);
        if let Some((memory, matter)) = said.memory {
            super::memory_panel::draw(framebuffer, drawn.bottom(), &memory, matter);
        }
        self.bubble = Some(drawn);
        let talking = (said.text.as_bytes().len() as u32).saturating_mul(TALK_MICROSECONDS_PER_CHARACTER).min(MOST_TALK_MICROSECONDS);
        self.talking_until = board::microseconds().wrapping_add(talking);
        self.help = said.help;
        self.draw_help(framebuffer);
    }

    pub fn draw_help(&self, framebuffer: &Framebuffer) {
        framebuffer.fill_rect(0, HELP_TOP, framebuffer.width, HELP_HEIGHT, HELP_BACKGROUND);
        crate::scene::hint::draw(framebuffer, HELP_LEFT, HELP_TOP, self.help.get(input::device()), HELP_COLOR);
    }

    pub fn animate(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>) {
        // The timer wraps around, so she's talking while it's less than half its count behind.
        let talking = self.talking_until.wrapping_sub(board::microseconds()) < u32::MAX / 2;
        self.pictures.animate(framebuffer, assets, talking);
    }
}
