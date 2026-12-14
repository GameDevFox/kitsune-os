use editor::reference::find;
use editor::wheel::{at, direction, Direction, Sticks, Step, Wheel, DIRECTIONS, GROUPS, NAME_MOST};
use editor::{Editor, Mode, Text};

const FULL: i16 = i16::MAX;
/// Half way out, past the dead zone, and a little inside it.
const PAST: i16 = i16::MAX / 2 + 100;
const INSIDE: i16 = i16::MAX / 2 - 100;

fn lean(towards: Direction) -> (i16, i16) {
    let diagonal = FULL / 4 * 3;
    match towards {
        Direction::Up => (0, FULL),
        Direction::UpRight => (diagonal, diagonal),
        Direction::Right => (FULL, 0),
        Direction::DownRight => (diagonal, -diagonal),
        Direction::Down => (0, -FULL),
        Direction::DownLeft => (-diagonal, -diagonal),
        Direction::Left => (-FULL, 0),
        Direction::UpLeft => (-diagonal, diagonal),
    }
}

#[test]
fn a_stick_leaning_past_the_dead_zone_has_a_direction() {
    for towards in DIRECTIONS {
        let (x, y) = lean(towards);
        assert_eq!(direction(x, y), Some(towards));
    }
    assert_eq!(direction(0, 0), None);
    assert_eq!(direction(INSIDE, 0), None);
    assert_eq!(direction(PAST, 0), Some(Direction::Right));
}

#[test]
fn the_edge_between_straight_and_diagonal_is_at_22_and_a_half_degrees() {
    // tan 20° is about 0.36 and tan 25° about 0.47.
    assert_eq!(direction(FULL, FULL / 100 * 36), Some(Direction::Right));
    assert_eq!(direction(FULL, FULL / 100 * 47), Some(Direction::UpRight));
    assert_eq!(direction(-FULL / 100 * 47, -FULL), Some(Direction::DownLeft));
    assert_eq!(direction(-FULL / 100 * 36, -FULL), Some(Direction::Down));
}

/// The wheel was kept to compare with the table, which since 2026-12-11 has instructions the
/// wheel hasn't: those it has are each in one place.
#[test]
fn every_instruction_on_it_has_one_place_and_every_place_is_one() {
    for group in GROUPS.iter().flatten() {
        assert!(group.name.len() <= NAME_MOST, "{} is too long to draw", group.name);
        for &mnemonic in group.items.iter().flatten() {
            assert!(find(mnemonic).is_some(), "{mnemonic} isn't an instruction");
            let places = DIRECTIONS.iter().flat_map(|&group| DIRECTIONS.map(|item| at(group, item))).filter(|&found| found == Some(mnemonic)).count();
            assert_eq!(places, 1, "{mnemonic} is in {places} places");
        }
    }
}

fn held(left: Option<Direction>, right: Option<Direction>) -> Sticks {
    Sticks { open: true, cancel: false, confirm: false, look: false, left: left.map_or((0, 0), lean), right: right.map_or((0, 0), lean) }
}

const RELEASED: Sticks = Sticks { open: false, cancel: false, confirm: false, look: false, left: (0, 0), right: (0, 0) };

fn confirming(sticks: Sticks) -> Sticks {
    Sticks { confirm: true, ..sticks }
}

fn looking(sticks: Sticks) -> Sticks {
    Sticks { look: true, ..sticks }
}

#[test]
fn releasing_the_bumper_inserts_what_the_sticks_chose() {
    let mut wheel = Wheel::new();
    assert_eq!(wheel.step(RELEASED), Step::Unchanged);
    assert_eq!(wheel.step(held(None, None)), Step::Changed);
    assert!(wheel.shown());
    assert_eq!(wheel.step(held(Some(Direction::Up), None)), Step::Changed);
    assert_eq!(wheel.step(held(Some(Direction::Up), Some(Direction::Down))), Step::Changed);
    assert_eq!(wheel.step(held(Some(Direction::Up), Some(Direction::Down))), Step::Unchanged);
    assert_eq!(wheel.step(RELEASED), Step::Insert("str"));
    assert!(!wheel.shown());
    assert_eq!(wheel.step(RELEASED), Step::Unchanged);
}

#[test]
fn sticks_let_go_before_the_bumper_keep_their_last_direction() {
    let mut wheel = Wheel::new();
    wheel.step(held(Some(Direction::Right), Some(Direction::Left)));
    // Both spring back to the middle, then the bumper's let go.
    assert_eq!(wheel.step(held(None, None)), Step::Unchanged);
    assert_eq!(wheel.chosen(), Some("sub"));
    assert_eq!(wheel.step(RELEASED), Step::Insert("sub"));
}

#[test]
fn b_cancels_so_releasing_inserts_nothing() {
    let mut wheel = Wheel::new();
    wheel.step(held(Some(Direction::Right), Some(Direction::Right)));
    assert_eq!(wheel.step(Sticks { cancel: true, ..held(Some(Direction::Right), Some(Direction::Right)) }), Step::Changed);
    assert!(!wheel.shown());
    // Still held, sticks moving: nothing.
    assert_eq!(wheel.step(held(Some(Direction::Up), Some(Direction::Up))), Step::Unchanged);
    assert_eq!(wheel.step(RELEASED), Step::Unchanged);
    // And it opens afresh next time.
    assert_eq!(wheel.step(held(None, None)), Step::Changed);
    assert_eq!(wheel.chosen(), None);
}

#[test]
fn releasing_on_an_empty_place_or_before_choosing_just_closes() {
    let mut wheel = Wheel::new();
    wheel.step(held(Some(Direction::Up), None));
    assert_eq!(wheel.step(RELEASED), Step::Changed);
    // Memory has nothing to the right.
    wheel.step(held(Some(Direction::Up), Some(Direction::Right)));
    assert_eq!(wheel.chosen(), None);
    assert_eq!(wheel.step(RELEASED), Step::Changed);
}

#[test]
fn the_editor_inserts_a_chosen_instruction_in_its_64_bit_form() {
    let mut editor = Editor::new();
    editor.insert_instruction("add");
    editor.insert_instruction("nop");
    let mut text = Text::<64>::new();
    editor::write_word(editor.words()[0], &mut text).unwrap();
    assert_eq!(text.as_bytes(), b"add x0, x0, #0");
    assert_eq!(editor.words().len(), 2);
    assert_eq!(editor.mode(), Mode::Program);
    editor.insert_instruction("ldr");
    assert_eq!(editor.mode(), Mode::Form, "it has six");
    assert_eq!(editor.selected(), 2);
    assert_eq!(editor.insert_instruction("nothing"), editor::Outcome::Unchanged);
    assert_eq!(editor.words().len(), 3);
}

#[test]
fn the_right_bumper_inserts_and_closes_the_wheel_until_the_bumper_is_let_go() {
    let mut wheel = Wheel::new();
    let add = held(Some(Direction::Right), Some(Direction::Right));
    wheel.step(add);
    assert_eq!(wheel.step(confirming(add)), Step::Insert("add"));
    assert!(!wheel.shown());
    // Still held, sticks and bumper: nothing more, and letting go inserts nothing again.
    assert_eq!(wheel.step(confirming(add)), Step::Unchanged);
    assert_eq!(wheel.step(held(Some(Direction::Up), Some(Direction::Up))), Step::Unchanged);
    assert!(!wheel.shown());
    assert_eq!(wheel.step(RELEASED), Step::Unchanged);
    // Held again, it opens afresh.
    assert_eq!(wheel.step(held(None, None)), Step::Changed);
    assert!(wheel.shown());
    assert_eq!(wheel.chosen(), None);
}

#[test]
fn confirming_with_nothing_chosen_does_nothing() {
    let mut wheel = Wheel::new();
    wheel.step(held(Some(Direction::Up), None));
    assert_eq!(wheel.step(confirming(held(Some(Direction::Up), None))), Step::Unchanged);
    // A bumper already held as it opens doesn't count as a press.
    let mut wheel = Wheel::new();
    wheel.step(confirming(held(Some(Direction::Up), Some(Direction::Up))));
    assert_eq!(wheel.step(confirming(held(Some(Direction::Up), Some(Direction::Up)))), Step::Unchanged);
}

#[test]
fn y_looks_up_the_chosen_instruction_and_closes_the_wheel_without_inserting() {
    let mut wheel = Wheel::new();
    let add = held(Some(Direction::Right), Some(Direction::Right));
    wheel.step(add);
    assert_eq!(wheel.step(looking(add)), Step::LookUp("add"));
    assert!(!wheel.shown());
    assert_eq!(wheel.step(looking(add)), Step::Unchanged);
    assert_eq!(wheel.step(RELEASED), Step::Unchanged);
}

#[test]
fn y_with_nothing_chosen_or_held_as_it_opens_does_nothing() {
    let mut wheel = Wheel::new();
    wheel.step(held(Some(Direction::Right), None));
    assert_eq!(wheel.step(looking(held(Some(Direction::Right), None))), Step::Unchanged);
    assert!(wheel.shown());
    let mut wheel = Wheel::new();
    let add = held(Some(Direction::Right), Some(Direction::Right));
    wheel.step(looking(add));
    assert_eq!(wheel.step(looking(add)), Step::Unchanged);
    assert!(wheel.shown());
}

#[test]
fn a_bumper_held_for_something_else_doesnt_open_it() {
    let mut wheel = Wheel::new();
    let held = Sticks { open: true, left: lean(Direction::Right), right: lean(Direction::Right), ..Sticks::default() };
    wheel.keep_closed(true);
    assert_eq!((wheel.step(held), wheel.shown()), (Step::Unchanged, false));
    assert_eq!((wheel.step(Sticks::default()), wheel.shown()), (Step::Unchanged, false));
    // Let go of and pressed again, it opens.
    assert_eq!((wheel.step(held), wheel.shown()), (Step::Changed, true));
    let mut wheel = Wheel::new();
    wheel.keep_closed(false);
    assert_eq!((wheel.step(held), wheel.shown()), (Step::Changed, true));
}
