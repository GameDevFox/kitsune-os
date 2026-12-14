//! A lesson without code, from `levels::lesson`: Aki says each step in her bubble, and asks
//! its questions there, with the choices listed on the left, picked with Up and Down, or a
//! number key, and A. A wrong choice gets her hint, then another question. A number to enter
//! has the digits chart below her, and her coaching, in `entering`; a word to type has the
//! typing widget, and her coaching, in `spelling`. The last step passes the lesson.

use core::fmt::Write;

use actions::device::ByDevice;
use editor::Text;
use actions::codes::Offers;
use actions::digits::Digits;
use actions::wild::WildShown;
use levels::lesson::{Answered, Asking, Lesson, Question, Step, Walk, CHOICES};
use protocol::{Eyes, Mouth};

use super::entering::{self, Entry, Pressed};
use super::spelling::{Speller, Spelled};
use super::typing;
use super::talk::{self, Talk};
use super::{progress, Next};
use crate::scene::wild_menu;
use crate::assets::Assets;
use crate::input::{self, Action};
use crate::random::Hardware;
use crate::{text, time};
use crate::video::{Color, Framebuffer, BLACK};

const SAYING: ByDevice<&[u8]> = ByDevice { controller: b"{A} next   {B} back", keyboard: b"Enter next   Backspace back" };
const ASKING: ByDevice<&[u8]> = ByDevice { controller: b"{Up}{Down} choose   {A} answer   {B} back", keyboard: b"Up/Down or 1 to 4 choose   Enter answers   Backspace back" };
const RIGHT: ByDevice<&[u8]> = ByDevice { controller: b"{A} next   {B} back", keyboard: b"Enter next   Backspace back" };
const WRONG: ByDevice<&[u8]> = ByDevice { controller: b"{A} try another   {B} back", keyboard: b"Enter tries another   Backspace back" };
const ENTERING: ByDevice<&[u8]> = ByDevice { controller: b"{View} leaves", keyboard: b"Esc leaves" };
const AGAIN: ByDevice<&[u8]> = ByDevice { controller: b"{A} try again   {B} back", keyboard: b"Enter tries again   Backspace back" };
const SPELLING: ByDevice<&[u8]> = ByDevice { controller: b"{View} leaves", keyboard: b"Enter lists the words   Esc leaves" };
const NO_DICTIONARY: &[u8] = b"I can't find my dictionary: the card needs the file `words`.";
const DONE: ByDevice<&[u8]> = ByDevice { controller: b"{A} back to the levels", keyboard: b"Enter back to the levels" };

const PRAISE: &[u8] = b"That's right!";
const FINISHED: &[u8] = b"You finished the lesson! Well done.";

/// The choices, on the left, below her bubble and clear of her arm.
const CHOICES_LEFT: usize = 240;
const CHOICES_TOP: usize = 600;
const CHOICES_RIGHT: usize = 1000;
const CHOICE_SPACING: usize = 90;
const CHOICE_SCALE: usize = 2;
const POINTER: &[u8] = b">";
const POINTER_LEFT: usize = 160;
/// A number's longest, as `0xffffffffffffffff`, after its key, as `1  `.
const CHOICE_BYTES: usize = 24;
const QUESTION_BYTES: usize = 128;

const TEXT_COLOR: Color = 0xFFE0_E0E0;
const CHOSEN_COLOR: Color = 0xFFFB_923C;
const RIGHT_COLOR: Color = 0xFF4A_DE80;
const WRONG_COLOR: Color = 0xFFF0_4040;

/// What the screen shows of the step.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Showing {
    Saying,
    /// A question, its choice under the pointer.
    Asking(usize),
    /// A question answered: which choice, and how it went.
    Answered(usize, Answered),
    /// A number being entered, with the controller's digits.
    Entering,
    /// A number entered: right, or not.
    Entered(bool),
    /// A word being typed, or picked from those it could be.
    Spelling,
    /// A word picked: the one asked for, or not.
    Spelled(bool),
    Done,
}

pub struct LessonScene {
    place: usize,
    walk: Walk,
    talk: Talk,
    showing: Showing,
    random: Hardware,
    entry: Option<Entry>,
    speller: Option<Speller>,
    /// The wild menu, as last drawn over her bubble while a word's spelled.
    wild: Option<WildShown>,
}

fn asked(asking: &Asking, question: &Question) -> Text<QUESTION_BYTES> {
    let mut text = Text::new();
    let _ = (asking.ask)(question.value, &mut text);
    text
}

impl LessonScene {
    pub fn show(framebuffer: &Framebuffer, assets: &mut Option<Assets>, place: usize, lesson: &'static Lesson) -> Self {
        let mut random = Hardware::new();
        let walk = Walk::new(lesson, &mut random);
        let talk = Talk::show(framebuffer, assets, talk::saying(b"", Eyes::Open, Mouth::Smile, SAYING));
        let mut scene = Self { place, walk, talk, showing: Showing::Saying, random, entry: None, speller: None, wild: None };
        scene.show_step(framebuffer, assets);
        scene
    }

    /// Shows the step the walk's on.
    fn show_step(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>) {
        clear_choices(framebuffer);
        entering::clear(framebuffer);
        typing::clear(framebuffer);
        self.entry = None;
        self.speller = None;
        match self.walk.step() {
            Some(Step::Spell(spelling)) => {
                let Some(word) = self.walk.word() else { return };
                self.start_spelling(framebuffer, assets, Speller::new(spelling, word));
            }
            Some(Step::Enter(entering)) => {
                let Some(target) = self.walk.target() else { return };
                self.start_entry(framebuffer, assets, Entry::new(entering, target));
            }
            Some(Step::Say(line)) => {
                self.showing = Showing::Saying;
                self.talk.say(framebuffer, assets, talk::line(line, SAYING));
            }
            Some(Step::Ask(asking)) => {
                self.showing = Showing::Asking(0);
                self.show_question(framebuffer, assets, asking);
            }
            None => {
                progress::pass(self.place);
                self.showing = Showing::Done;
                self.talk.say(framebuffer, assets, talk::saying(FINISHED, Eyes::Sparkle, Mouth::Grin, DONE));
            }
        }
    }

    fn start_entry(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, entry: Entry) {
        self.showing = Showing::Entering;
        self.talk.say(framebuffer, assets, talk::saying(entry.said().as_bytes(), Eyes::Open, Mouth::Smile, ENTERING));
        entry.draw(framebuffer);
        self.entry = Some(entry);
    }

    /// Takes a press into the number being entered: LB erases, rather than going back.
    fn enter(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, action: Action) {
        let Some(entry) = self.entry.as_mut() else { return };
        let pressed = entry.press(action);
        entry.draw(framebuffer);
        match pressed {
            Pressed::Quiet => {}
            Pressed::Coached => self.talk.say(framebuffer, assets, talk::saying(entry.said().as_bytes(), Eyes::Open, Mouth::Smile, ENTERING)),
            Pressed::Finished(true) => {
                self.showing = Showing::Entered(true);
                self.talk.say(framebuffer, assets, talk::saying(PRAISE, Eyes::Sparkle, Mouth::Grin, RIGHT));
            }
            Pressed::Finished(false) => {
                self.showing = Showing::Entered(false);
                self.talk.say(framebuffer, assets, talk::saying(entry.missed().as_bytes(), Eyes::Open, Mouth::Open, AGAIN));
            }
        }
    }

    /// While a number's entered, the controller is all digits; while a word's typed, all
    /// letters, then codes for the words it could be.
    pub fn offers(&self) -> Offers {
        match (&self.speller, self.showing) {
            (Some(speller), Showing::Spelling) => speller.offers(),
            (_, Showing::Entering) => Offers { digits: Digits::Open, ..Offers::NONE },
            _ => Offers::NONE,
        }
    }

    fn start_spelling(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, mut speller: Speller) {
        self.showing = Showing::Spelling;
        let asked = speller.said();
        let said = if super::dictionary::words().is_some() { asked.as_bytes() } else { NO_DICTIONARY };
        self.talk.say(framebuffer, assets, talk::saying(said, Eyes::Open, Mouth::Smile, SPELLING));
        speller.draw(framebuffer);
        self.speller = Some(speller);
    }

    /// The wild menu over her bubble while RB's held, on a step that has it, once it's held
    /// long enough not to be a tap; drawn again after anything she says, which would cover
    /// it, and when it closes, her and her bubble drawn again whole.
    fn wild_menu(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, pressed: bool) {
        let now = time::uptime_microseconds();
        let wild = input::wild().filter(|shown| self.showing == Showing::Spelling && now.saturating_sub(shown.since) >= wild_menu::SHOW_AFTER_MICROSECONDS);
        if wild == self.wild && !(pressed && wild.is_some()) {
            return;
        }
        self.wild = wild;
        match (wild, self.speller.as_mut()) {
            (Some(shown), _) => wild_menu::draw(framebuffer, shown, wild_menu::NARROW, wild_menu::width(wild_menu::NARROW), false),
            (None, Some(speller)) => {
                self.talk = Talk::show(framebuffer, assets, talk::saying(speller.said().as_bytes(), Eyes::Open, Mouth::Smile, SPELLING));
                speller.draw(framebuffer);
            }
            (None, None) => {}
        }
    }

    /// Takes a press into the word being typed: LB erases, rather than going back.
    fn spell(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, action: Action) {
        let Some(speller) = self.speller.as_mut() else { return };
        match speller.press(framebuffer, action) {
            Spelled::Quiet => {}
            Spelled::Coached => self.talk.say(framebuffer, assets, talk::saying(speller.said().as_bytes(), Eyes::Open, Mouth::Smile, SPELLING)),
            Spelled::Picked(true) => {
                self.showing = Showing::Spelled(true);
                self.talk.say(framebuffer, assets, talk::saying(PRAISE, Eyes::Sparkle, Mouth::Grin, RIGHT));
            }
            Spelled::Picked(false) => {
                self.showing = Showing::Spelled(false);
                self.talk.say(framebuffer, assets, talk::saying(speller.missed().as_bytes(), Eyes::Open, Mouth::Open, AGAIN));
            }
        }
    }

    fn show_question(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, asking: &Asking) {
        let Some(question) = self.walk.question().copied() else { return };
        self.talk.say(framebuffer, assets, talk::saying(asked(asking, &question).as_bytes(), Eyes::Open, Mouth::Smile, ASKING));
        self.draw_choices(framebuffer, asking, &question);
    }

    fn asking(&self) -> Option<&'static Asking> {
        match self.walk.step() {
            Some(Step::Ask(asking)) => Some(asking),
            _ => None,
        }
    }

    fn draw_choices(&self, framebuffer: &Framebuffer, asking: &Asking, question: &Question) {
        clear_choices(framebuffer);
        for (place, choice) in question.choices.iter().enumerate() {
            let top = CHOICES_TOP + place * CHOICE_SPACING;
            let color = match self.showing {
                Showing::Asking(chosen) if chosen == place => CHOSEN_COLOR,
                Showing::Answered(..) if choice.wrong.is_none() => RIGHT_COLOR,
                Showing::Answered(chosen, Answered::Wrong(_)) if chosen == place => WRONG_COLOR,
                _ => TEXT_COLOR,
            };
            if matches!(self.showing, Showing::Asking(chosen) | Showing::Answered(chosen, _) if chosen == place) {
                text::draw_scaled(framebuffer, POINTER_LEFT, top, CHOICE_SCALE, POINTER, color);
            }
            let mut line = Text::<CHOICE_BYTES>::new();
            let _ = write!(line, "{}  ", place + 1);
            let _ = asking.answered.write(choice.value, &mut line);
            text::draw_scaled(framebuffer, CHOICES_LEFT, top, CHOICE_SCALE, line.as_bytes(), color);
        }
    }

    pub fn frame(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, actions: &[Action]) -> Next {
        for &action in actions {
            if self.showing == Showing::Entering {
                self.enter(framebuffer, assets, action);
                continue;
            }
            if self.showing == Showing::Spelling {
                self.spell(framebuffer, assets, action);
                continue;
            }
            if action == Action::Back {
                return Next::Pop;
            }
            match self.showing {
                Showing::Saying if action == Action::Confirm => {
                    self.walk.next(&mut self.random);
                    self.show_step(framebuffer, assets);
                }
                Showing::Asking(chosen) => self.ask(framebuffer, assets, chosen, action),
                Showing::Answered(_, Answered::Right) if action == Action::Confirm => {
                    self.walk.next(&mut self.random);
                    self.show_step(framebuffer, assets);
                }
                Showing::Answered(_, Answered::Wrong(_)) if action == Action::Confirm => self.show_step(framebuffer, assets),
                Showing::Entered(true) if action == Action::Confirm => {
                    self.walk.next(&mut self.random);
                    self.show_step(framebuffer, assets);
                }
                Showing::Entered(false) if action == Action::Confirm => {
                    if let Some(entry) = self.entry.take() {
                        self.start_entry(framebuffer, assets, entry.again());
                    }
                }
                Showing::Spelled(true) if action == Action::Confirm => {
                    self.walk.next(&mut self.random);
                    self.show_step(framebuffer, assets);
                }
                Showing::Spelled(false) if action == Action::Confirm => {
                    if let Some(speller) = self.speller.take() {
                        self.start_spelling(framebuffer, assets, speller.again());
                    }
                }
                Showing::Done if action == Action::Confirm => return Next::Pop,
                _ => {}
            }
        }
        if let Some(speller) = self.speller.as_mut() {
            speller.frame(framebuffer);
        }
        self.wild_menu(framebuffer, assets, !actions.is_empty());
        self.talk.animate(framebuffer, assets);
        Next::Stay
    }

    /// Moves the pointer, or answers, while a question's asked.
    fn ask(&mut self, framebuffer: &Framebuffer, assets: &mut Option<Assets>, chosen: usize, action: Action) {
        let Some(asking) = self.asking() else { return };
        let Some(question) = self.walk.question().copied() else { return };
        let moved = match action {
            Action::Up => Some((chosen + CHOICES - 1) % CHOICES),
            Action::Down => Some((chosen + 1) % CHOICES),
            Action::Char(key @ b'1'..=b'4') => Some(usize::from(key - b'1')),
            Action::Confirm => {
                let Some(answered) = self.walk.answer(chosen, &mut self.random) else { return };
                self.showing = Showing::Answered(chosen, answered);
                let said = match answered {
                    Answered::Right => talk::saying(PRAISE, Eyes::Sparkle, Mouth::Grin, RIGHT),
                    Answered::Wrong(why) => talk::saying(why.as_bytes(), Eyes::Open, Mouth::Open, WRONG),
                };
                self.talk.say(framebuffer, assets, said);
                // The question answered, not the next one the walk has ready after a wrong one.
                self.draw_choices(framebuffer, asking, &question);
                None
            }
            _ => None,
        };
        if let Some(chosen) = moved {
            self.showing = Showing::Asking(chosen);
            self.draw_choices(framebuffer, asking, &question);
        }
    }

    pub fn change_device(&mut self, framebuffer: &Framebuffer) {
        self.talk.draw_help(framebuffer);
        // The typing chart is the controller's or the keyboard's.
        if let (Some(speller), Showing::Spelling) = (&mut self.speller, self.showing) {
            speller.draw(framebuffer);
        }
    }
}

fn clear_choices(framebuffer: &Framebuffer) {
    framebuffer.fill_rect(0, CHOICES_TOP, CHOICES_RIGHT, CHOICES * CHOICE_SPACING, BLACK);
}
