//! Walking a lesson without code, and the hex lesson's questions.

use std::collections::HashSet;

use levels::lesson::{Answered, Lesson, Step, Walk};
use levels::{Activity, Seeded, LEVELS};

const SEEDS: u64 = 200;

fn hex() -> &'static Lesson {
    LEVELS.iter().find_map(|activity| match activity {
        Activity::Lesson(lesson) if lesson.name == "hex" => Some(*lesson),
        _ => None,
    })
    .unwrap()
}

/// Walks to the `nth` question, answering every one before it right.
fn at_question(nth: usize, random: &mut Seeded) -> Walk {
    let mut walk = Walk::new(hex(), random);
    let mut seen = 0;
    loop {
        if let Some(question) = walk.question() {
            if seen == nth {
                return walk;
            }
            seen += 1;
            assert_eq!(walk.answer(question.right(), random), Some(Answered::Right));
        }
        walk.next(random);
        assert!(!walk.finished(), "fewer than {} questions", nth + 1);
    }
}

fn questions() -> usize {
    hex().steps.iter().filter(|step| matches!(step, Step::Ask(_))).count()
}

#[test]
fn every_question_has_one_right_answer_among_distinct_choices_each_wrong_one_saying_why() {
    for seed in 0..SEEDS {
        let mut random = Seeded::new(seed);
        for nth in 0..questions() {
            let walk = at_question(nth, &mut random);
            let question = walk.question().unwrap();
            let values: HashSet<u64> = question.choices.iter().map(|choice| choice.value).collect();
            assert_eq!(values.len(), question.choices.len(), "seed {seed}, question {nth}: {question:?}");
            assert_eq!(question.choices.iter().filter(|choice| choice.wrong.is_none()).count(), 1);
            assert_eq!(question.choices[question.right()].value, question.value, "the answer is the number asked about, written the other way");
        }
    }
}

#[test]
fn the_right_answer_moves_around() {
    let places: HashSet<usize> = (0..SEEDS).map(|seed| at_question(0, &mut Seeded::new(seed)).question().unwrap().right()).collect();
    assert_eq!(places.len(), levels::lesson::CHOICES);
}

#[test]
fn a_wrong_answer_says_why_and_asks_again_on_the_same_step() {
    let mut random = Seeded::new(3);
    let mut walk = at_question(1, &mut random);
    let (step, _) = walk.progress();
    let question = *walk.question().unwrap();
    let wrong = (question.right() + 1) % question.choices.len();
    assert_eq!(walk.answer(wrong, &mut random), Some(Answered::Wrong(question.choices[wrong].wrong.unwrap())));
    assert_eq!(walk.progress().0, step, "still on it");
    assert_ne!(walk.question().map(|asked| asked.value), Some(question.value), "with a new question, about another number");
}

#[test]
fn a_retry_asks_about_another_number_even_with_only_six_to_choose_from() {
    for seed in 0..SEEDS {
        let mut random = Seeded::new(seed);
        let mut walk = at_question(0, &mut random);
        let question = *walk.question().unwrap();
        walk.answer((question.right() + 1) % question.choices.len(), &mut random);
        assert_ne!(walk.question().unwrap().value, question.value, "seed {seed}");
    }
}

#[test]
fn saying_steps_take_no_answer_and_the_end_is_finished() {
    let mut random = Seeded::new(1);
    let mut walk = Walk::new(hex(), &mut random);
    assert!(matches!(walk.step(), Some(Step::Say(_))));
    assert_eq!(walk.answer(0, &mut random), None);
    while !walk.finished() {
        if let Some(question) = walk.question() {
            let right = question.right();
            walk.answer(right, &mut random);
        }
        walk.next(&mut random);
    }
    assert!(walk.step().is_none());
}

/// The to-hex question, the fourth.
const TO_HEX: usize = 3;

#[test]
fn writing_in_hex_offers_the_decimal_digits_with_0x_in_front_as_a_slip() {
    for seed in 0..SEEDS {
        let walk = at_question(TO_HEX, &mut Seeded::new(seed));
        let question = walk.question().unwrap();
        // 42 gives 0x42: its decimal digits read as hex.
        let slip = u64::from_str_radix(&question.value.to_string(), 16).unwrap();
        assert!(question.choices.iter().any(|choice| choice.value == slip && choice.wrong.is_some()), "{question:?}");
    }
}

fn numbers() -> &'static Lesson {
    levels::LEVELS
        .iter()
        .find_map(|activity| match activity {
            Activity::Lesson(lesson) if lesson.name == "numbers" => Some(*lesson),
            _ => None,
        })
        .unwrap()
}

/// Every number to enter fits the field the lesson gives it, 4 hex digits, and is picked
/// afresh within its range.
#[test]
fn each_number_to_enter_is_in_its_range_and_fits() {
    use levels::lesson::Target;
    let mut random = Seeded::new(7);
    let mut walk = Walk::new(numbers(), &mut random);
    let mut entered = 0;
    while let Some(step) = walk.step() {
        if let Step::Enter(entering) = step {
            let target = walk.target().unwrap();
            let (lowest, highest) = match entering.target {
                Target::Is(value) => (value, value),
                Target::Between(lowest, highest) => (lowest, highest),
            };
            assert!((lowest..=highest).contains(&target) && target <= 0xffff, "{target}");
            entered += 1;
        } else {
            assert_eq!(walk.target(), None);
        }
        walk.next(&mut random);
    }
    assert_eq!(entered, 10, "two coached in each mode, and three alone in each");
}

/// A target from a range is never past either end, and can be either.
#[test]
fn a_range_gives_both_ends_and_nothing_past_them() {
    use levels::coach::Mode;
    use levels::lesson::{Entering, Target};
    static TINY: Lesson = Lesson { name: "tiny", title: "", steps: &[Step::Enter(Entering { target: Target::Between(5, 6), mode: Mode::Hex, coached: false })] };
    let targets: HashSet<u64> = (0..SEEDS).map(|seed| Walk::new(&TINY, &mut Seeded::new(seed)).target().unwrap()).collect();
    assert_eq!(targets, HashSet::from([5, 6]));
}

fn words() -> &'static Lesson {
    LEVELS.iter().find_map(|activity| match activity {
        Activity::Lesson(lesson) if lesson.name == "words" => Some(*lesson),
        _ => None,
    }).unwrap()
}

/// Each word to type is one of its step's, in lower case letters a typist has, and every one
/// of a pool is given in time.
#[test]
fn each_word_to_type_is_one_of_its_steps_and_each_is_given() {
    let mut random = Seeded::new(5);
    let mut given = HashSet::new();
    for _ in 0..64 {
        let mut walk = Walk::new(words(), &mut random);
        while let Some(step) = walk.step() {
            if let Step::Spell(spelling) = step {
                let word = walk.word().unwrap();
                assert!(spelling.words.contains(&word));
                assert!(word.bytes().all(|letter| letter.is_ascii_lowercase()), "{word}");
                given.insert(word);
            } else {
                assert_eq!(walk.word(), None);
            }
            walk.next(&mut random);
        }
    }
    let every: HashSet<&str> = words().steps.iter().filter_map(|step| if let Step::Spell(spelling) = step { Some(spelling.words) } else { None }).flatten().copied().collect();
    assert_eq!(given, every);
}
