//! The third lesson without code: typing words with the controller, the user's design of
//! 2026-12-12. Aki coaches six words a press at a time, each showing one thing more: base
//! letters, the wild, turning the page, LT's letters rescuing a word further down, picking a
//! longer word early, and her name spelled from the wild menu, picked as typed. Then three are left to the learner, each longer than the
//! last, picked from a few at random. Every word was checked against the dictionary the card
//! holds, as Aki coaches it typed: each is first in its list, but camp, 14th, on the second
//! page, to turn to; and map, 11th with wilds, which LT's m and p bring to the front.

use protocol::{Eyes, Mouth};

use crate::lesson::{Lesson, Spelling, Step};
use crate::Line;

const fn coached(word: &'static [&'static str], early: bool, shifted: bool) -> Step {
    Step::Spell(Spelling { words: word, coached: true, early, shifted, menu: false })
}

/// Spelled out from the wild menu, and picked as typed.
const fn spelled_out(word: &'static [&'static str]) -> Step {
    Step::Spell(Spelling { words: word, coached: true, early: false, shifted: false, menu: true })
}

const fn alone(words: &'static [&'static str]) -> Step {
    Step::Spell(Spelling { words, coached: false, early: true, shifted: true, menu: false })
}

/// On your own: base letters only, then with a wild or two, then long.
pub const EASY: [&str; 5] = ["water", "star", "stone", "thanks", "horse"];
pub const MEDIUM: [&str; 5] = ["happy", "money", "today", "window", "yellow"];
pub const LONG: [&str; 5] = ["together", "tomorrow", "birthday", "breakfast", "kitchen"];

pub static WORDS_LESSON: Lesson = Lesson {
    name: "words",
    title: "Typing words",
    steps: &[
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Let's type words with the", b"controller! Eight letters have a", b"button each, the most common:", b"a e i o, and n r s t."] }),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"The chart shows which is where.", b"Every other letter is {RB}, the", b"wild, and {LB} erases one."] }),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"The words it could be are listed,", b"most common first. Hold {RT}, and", b"press the code by yours to pick it.", b"Let's try one together!"] }),
        coached(&["one"], false, false),
        Step::Say(Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Nice! Now one with a letter", b"that has no button."] }),
        coached(&["the"], false, false),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Smile, text: &[b"Sometimes the word is further down", b"the list. Flick {RS} down for the", b"next page, and up to go back."] }),
        coached(&["camp"], false, false),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Holding {LT} gives eight more letters", b"on the same buttons: b c d g k l m p.", b"They're optional, but when a word's", b"further down, they bring it up front."] }),
        coached(&["map"], false, true),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"Longer words it could be the start", b"of come last, so a word can often", b"be picked before it's all typed."] }),
        coached(&["program"], true, false),
        Step::Say(Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"Holding {RB} opens a menu of every", b"character, each with a code of two", b"buttons. Keep {RB} held, press them,", b"and let go to close it."] }),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"That spells words the dictionary", b"hasn't got, like my name! A word", b"spelled out whole is listed first,", b"just as it's typed."] }),
        spelled_out(&["aki"]),
        Step::Say(Line { eyes: Eyes::Happy, mouth: Mouth::Grin, text: &[b"You've got it! Now three on your", b"own, each a bit longer, with no", b"help from me this time."] }),
        alone(&EASY),
        alone(&MEDIUM),
        alone(&LONG),
        Step::Say(Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"That's it! You can type any word", b"now, wherever one's asked for."] }),
    ],
};
