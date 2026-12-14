//! Worlds, runs of `LEVELS` numbered as Mario's are, and the sets a level counts toward.

use levels::worlds::{also, levels_of, placed, Set, ALSO, WORLDS};
use levels::{place, LEVELS};

#[test]
fn the_first_level_is_1_1() {
    assert_eq!(placed(0), (0, 0));
}

#[test]
fn a_level_after_the_first_world_starts_its_count_again() {
    let first = WORLDS[0].count;
    assert_eq!(placed(first), (1, 0));
    assert_eq!(placed(first + 1), (1, 1));
}

#[test]
fn the_last_level_is_in_the_last_world() {
    let last = WORLDS.len() - 1;
    assert_eq!(placed(LEVELS.len() - 1), (last, WORLDS[last].count - 1));
}

#[test]
fn every_level_is_in_exactly_one_world_in_order() {
    let mut next = 0;
    for world in 0..WORLDS.len() {
        let levels = levels_of(world);
        assert_eq!(levels.start, next, "world {world} starts where the one before ended");
        assert!(!levels.is_empty(), "world {world} has levels");
        levels.clone().for_each(|level| assert_eq!(placed(level).0, world));
        next = levels.end;
    }
    assert_eq!(next, LEVELS.len());
}

#[test]
fn every_level_named_for_a_set_exists() {
    for (name, _) in ALSO {
        assert!(place(name).is_some(), "{name} isn't a level");
    }
}

#[test]
fn a_level_named_for_sets_counts_toward_them() {
    let words = place("words").expect("the words lesson");
    assert_eq!(also(words), [Set::GettingAround]);
}

#[test]
fn a_level_named_for_no_set_counts_only_toward_its_world() {
    assert_eq!(also(place("add").expect("add")), []);
}

#[test]
fn no_level_also_counts_toward_its_own_world() {
    for (name, sets) in ALSO {
        let world = WORLDS[placed(place(name).unwrap()).0].set;
        assert!(!sets.contains(&world), "{name} lists its own world's set");
    }
}
