//! What every lesson's questions must be, whichever lesson: one right answer among distinct
//! choices, each wrong one saying why, and for the Binary and Negative numbers lessons, the
//! right answer actually right.

use std::collections::HashSet;

use levels::lesson::{Answered, Lesson, Question, Step, Walk};
use levels::{Activity, Seeded, LEVELS};

const SEEDS: u64 = 200;

fn lesson(name: &str) -> &'static Lesson {
    LEVELS.iter().find_map(|activity| match activity {
        Activity::Lesson(lesson) if lesson.name == name => Some(*lesson),
        _ => None,
    })
    .unwrap_or_else(|| panic!("no lesson called {name}"))
}

/// Every question a walk through `lesson` asks, answering each right, from `seed`.
fn questions(lesson: &'static Lesson, seed: u64) -> Vec<Question> {
    let mut random = Seeded::new(seed);
    let mut walk = Walk::new(lesson, &mut random);
    let mut asked = Vec::new();
    while !walk.finished() {
        if let Some(&question) = walk.question() {
            asked.push(question);
            assert_eq!(walk.answer(question.right(), &mut random), Some(Answered::Right));
        }
        walk.next(&mut random);
    }
    asked
}

#[test]
fn every_lessons_questions_have_one_right_answer_among_distinct_choices() {
    for activity in LEVELS {
        let Activity::Lesson(lesson) = activity else { continue };
        let asks = lesson.steps.iter().filter(|step| matches!(step, Step::Ask(_))).count();
        for seed in 0..SEEDS {
            let asked = questions(lesson, seed);
            assert_eq!(asked.len(), asks, "{}", lesson.name);
            for question in asked {
                let values: HashSet<u64> = question.choices.iter().map(|choice| choice.value).collect();
                assert_eq!(values.len(), question.choices.len(), "{}, seed {seed}: {question:?}", lesson.name);
                assert_eq!(question.choices.iter().filter(|choice| choice.wrong.is_none()).count(), 1);
            }
        }
    }
}

/// The right choice of each of `name`'s questions, with the value asked about.
fn answers(name: &str) -> Vec<Vec<(u64, u64)>> {
    let lesson = lesson(name);
    (0..SEEDS).map(|seed| questions(lesson, seed).iter().map(|question| (question.value, question.choices[question.right()].value)).collect()).collect()
}

#[test]
fn binary_asks_reading_writing_and_from_hex_each_answered_as_the_same_number() {
    for asked in answers("binary") {
        assert_eq!(asked.len(), 3);
        for (value, right) in asked {
            assert_eq!(value, right);
        }
    }
}

#[test]
fn negative_numbers_are_two_s_complement_in_a_byte_and_a_register() {
    for asked in answers("negative") {
        let [(minus_in_byte, byte), (signed_byte, as_signed), (minus_in_register, register)] = asked[..] else { panic!("{asked:?}") };
        // Asked about -n in a byte: n is 0x100 less the value asked about.
        assert_eq!(byte, minus_in_byte);
        assert_eq!(i64::from(signed_byte as u8 as i8), as_signed as i64, "0x{signed_byte:x} as a signed byte");
        assert_eq!(register, minus_in_register);
        assert!((register as i64) < 0);
    }
}

#[test]
fn signed_choices_are_written_with_their_minus() {
    let mut written = String::new();
    levels::lesson::Base::Signed.write(5u64.wrapping_neg(), &mut written).unwrap();
    assert_eq!(written, "-5");
}
