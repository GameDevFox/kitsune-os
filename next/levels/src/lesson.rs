//! Lessons without code, as "Lessons without code" in `docs/vision.md` lays out: Aki explains
//! a little, then asks a question to check it's understood, and so on. Questions are made
//! afresh each time from a random number, as a level's cases are, so answers can't be
//! memorised, and every wrong choice says what it got wrong. A question must be answered
//! right to go on; a wrong answer gets its hint, then a new question of the same kind.
//!
//! Questions are multiple choice, picked with Up, Down and A, or a number key, rather than on
//! LT, which is to come. A step can also have a number entered, with the controller's digits,
//! coached by Aki a press at a time, or not: see `coach`. Or a word typed with the
//! controller's letters and picked from those it could be, likewise: see `spell`.

use core::fmt::{self, Write};

use crate::coach::Mode;
use crate::{below, Line, Random};

/// How many choices a question offers.
pub const CHOICES: usize = 4;
/// Tries at a new question about a different number after a wrong answer, which a kind with
/// few numbers, as the six letter digits, could otherwise repeat.
const RETRIES: usize = 16;

/// How a number's written, in a question or a choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    Decimal,
    /// With `0x` in front.
    Hex,
    /// With `0b` in front.
    Binary,
    /// In decimal, read as a signed number, so the top bit set is negative.
    Signed,
}

impl Base {
    pub fn write(self, value: u64, out: &mut dyn Write) -> fmt::Result {
        match self {
            Base::Decimal => write!(out, "{value}"),
            Base::Hex => write!(out, "0x{value:x}"),
            Base::Binary => write!(out, "0b{value:b}"),
            Base::Signed => write!(out, "{}", value as i64),
        }
    }
}

/// One choice: its number, and what choosing it shows was misunderstood, or `None` for the
/// right one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub value: u64,
    pub wrong: Option<&'static str>,
}

/// A question asked about `value`, with its choices, written as its `Asking` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Question {
    pub value: u64,
    pub choices: [Choice; CHOICES],
}

impl Question {
    /// Which choice is right.
    pub fn right(&self) -> usize {
        self.choices.iter().position(|choice| choice.wrong.is_none()).unwrap_or_default()
    }
}

/// A kind of question, which makes a new one each time it's asked.
pub struct Asking {
    /// What Aki asks about `value`, such as "What's 0x1b in decimal?"
    pub ask: fn(u64, &mut dyn Write) -> fmt::Result,
    /// How the choices are written.
    pub answered: Base,
    /// The value asked about, and the right answer then three wrong ones, each with what it
    /// shows, in any order: they're shuffled.
    pub make: fn(&mut dyn Random) -> (u64, [Choice; CHOICES]),
}

/// A number to enter: always the same, or picked afresh from a range, both ends in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Is(u64),
    Between(u64, u64),
}

/// A number to enter, shown in `mode`'s base, and coached in that mode if `coached`; if not,
/// either mode does.
pub struct Entering {
    pub target: Target,
    pub mode: Mode,
    pub coached: bool,
}

/// A word to type and pick: one of `words`, picked at random, coached by Aki a press at a
/// time if `coached`. Picked as soon as it's listed, before it's all typed, if `early`. Aki
/// coaches its shifted letters with LT if `shifted`, and with the wild otherwise, as they're
/// for rescuing a word that's further down.
pub struct Spelling {
    pub words: &'static [&'static str],
    pub coached: bool,
    pub early: bool,
    pub shifted: bool,
    /// Whether every character's on offer, from the wild menu on held RB, a letter with no
    /// button spelled from it rather than the wild, and the word picked as typed.
    pub menu: bool,
}

pub enum Step {
    Say(Line),
    Ask(Asking),
    Enter(Entering),
    Spell(Spelling),
}

pub struct Lesson {
    /// Its permanent name, which progress is kept under.
    pub name: &'static str,
    pub title: &'static str,
    pub steps: &'static [Step],
}

/// Whether a choice was right, and if not, why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answered {
    Right,
    Wrong(&'static str),
}

/// Going through a lesson: the step showing, and the question asked there, if it asks one.
pub struct Walk {
    lesson: &'static Lesson,
    step: usize,
    question: Option<Question>,
    /// The number to enter, if the step has one entered.
    target: Option<u64>,
    /// The word to type, if the step has one typed.
    word: Option<&'static str>,
}

/// Puts `choices` in a random order, by Fisher and Yates's shuffle.
fn shuffle(choices: &mut [Choice; CHOICES], random: &mut dyn Random) {
    for last in (1..CHOICES).rev() {
        choices.swap(last, crate::below(random, last as u64 + 1) as usize);
    }
}

impl Walk {
    pub fn new(lesson: &'static Lesson, random: &mut dyn Random) -> Self {
        let mut walk = Self { lesson, step: 0, question: None, target: None, word: None };
        walk.ask(random);
        walk
    }

    pub fn lesson(&self) -> &'static Lesson {
        self.lesson
    }

    /// The step showing, by its place, or `None` once the lesson's finished.
    pub fn step(&self) -> Option<&'static Step> {
        self.lesson.steps.get(self.step)
    }

    /// How far through it is: the step's place, and how many there are.
    pub fn progress(&self) -> (usize, usize) {
        (self.step, self.lesson.steps.len())
    }

    pub fn question(&self) -> Option<&Question> {
        self.question.as_ref()
    }

    pub fn target(&self) -> Option<u64> {
        self.target
    }

    pub fn word(&self) -> Option<&'static str> {
        self.word
    }

    /// A new question, if the step asks one.
    fn ask(&mut self, random: &mut dyn Random) {
        self.question = match self.step() {
            Some(Step::Ask(asking)) => {
                let (value, mut choices) = (asking.make)(random);
                shuffle(&mut choices, random);
                Some(Question { value, choices })
            }
            _ => None,
        };
        self.target = match self.step() {
            Some(Step::Enter(Entering { target: Target::Is(value), .. })) => Some(*value),
            Some(Step::Enter(Entering { target: Target::Between(lowest, highest), .. })) => Some(lowest + below(random, highest - lowest + 1)),
            _ => None,
        };
        self.word = match self.step() {
            Some(Step::Spell(spelling)) => spelling.words.get(below(random, spelling.words.len() as u64) as usize).copied(),
            _ => None,
        };
    }

    /// Goes on from a step that says something, or a question answered right.
    pub fn next(&mut self, random: &mut dyn Random) {
        self.step += 1;
        self.ask(random);
    }

    /// Takes the choice at `place` as the answer to the question showing. A wrong one gets a
    /// new question in its place, for after its hint.
    pub fn answer(&mut self, place: usize, random: &mut dyn Random) -> Option<Answered> {
        let choice = *self.question.as_ref()?.choices.get(place)?;
        match choice.wrong {
            None => Some(Answered::Right),
            Some(why) => {
                let before = self.question.map(|question| question.value);
                for _ in 0..RETRIES {
                    self.ask(random);
                    if self.question.map(|question| question.value) != before {
                        break;
                    }
                }
                Some(Answered::Wrong(why))
            }
        }
    }

    pub fn finished(&self) -> bool {
        self.step >= self.lesson.steps.len()
    }
}
