//! World 8: calling a helper, saving the return address, and recursion, and the row limit
//! that makes calling the short way.

use den::Registers;
use levels::{by_name, Check, Data, Ran, Seeded, Verdict};

mod common;
use common::{check, check_memory, finished, finished_with, said};

fn bits(value: u64) -> u64 {
    u64::from(value.count_ones())
}

fn passes(failed: &Check) {
    assert_eq!(failed.verdict(), Some(Verdict::Passed), "{}", said(failed));
}

fn hints(failed: &Check, hint: &str) {
    assert!(said(failed).contains(hint), "wanting {hint:?}: {:?}", said(failed));
}

#[test]
fn call_passes_and_knows_one_call_and_x9() {
    passes(&check("call", finished(|r| r.x[0] = bits(r.x[0]) + bits(r.x[1]))));
    hints(&check("call", finished(|r| r.x[0] = bits(r.x[0]))), "for x1");
    hints(&check("call", finished(|r| r.x[0] = 2 * bits(r.x[1]))), "x9 and x10");
}

#[test]
fn save_return_passes_and_knows_a_lost_x30_and_x9() {
    passes(&check("save-return", finished(|r| r.x[0] = bits(r.x[0]) + bits(r.x[1]) + bits(r.x[2]))));
    hints(&check("save-return", |_: &mut Registers| Ran::TooLong), "x30");
    hints(&check("save-return", finished(|r| r.x[0] = 2 * bits(r.x[2]))), "x9 and x10");
}

#[test]
fn a_program_over_the_row_limit_runs_no_cases() {
    let level = by_name("call").unwrap();
    let most = level.most_rows.unwrap();
    let over = Check::new(level, &mut Seeded::new(1)).with_rows(most + 1);
    assert_eq!(over.verdict(), Some(Verdict::TooManyRows { rows: most + 1, most }));
    assert_eq!(over.next(), None, "no case runs");
    let within = Check::new(level, &mut Seeded::new(1)).with_rows(most);
    assert_eq!((within.verdict(), within.progress().1 > 0), (None, true), "at the limit, it runs");
}

#[test]
fn a_level_without_a_limit_takes_any_length() {
    let level = by_name("add").unwrap();
    assert!(Check::new(level, &mut Seeded::new(1)).with_rows(usize::MAX).next().is_some());
}

#[test]
fn the_starting_helpers_are_room_short_of_their_limits() {
    for name in ["call", "save-return"] {
        let level = by_name(name).unwrap();
        assert!(level.starting.len() < level.most_rows.unwrap(), "{name}");
    }
}

/// The tree's sum, following only the sides `follow` allows.
fn tree(data: &Data, at: usize, follow: &dyn Fn(usize) -> bool) -> u64 {
    let child = |side: usize| match usize::from(data[at + side]) {
        0 => 0,
        next if follow(side) => tree(data, next, follow),
        _ => 0,
    };
    u64::from(data[at]) + child(1) + child(2)
}

#[test]
fn recursion_passes_and_knows_one_side_and_a_lost_x30() {
    passes(&check_memory("recursion", finished_with(|r, data| r.x[0] = tree(data, 0, &|_| true))));
    hints(&check_memory("recursion", finished_with(|r, data| r.x[0] = tree(data, 0, &|side| side == 1))), "only down the left");
    hints(&check_memory("recursion", finished_with(|r, data| r.x[0] = tree(data, 0, &|side| side == 2))), "only down the right");
    hints(&check_memory("recursion", |_: &mut Registers, _: &mut Data| Ran::TooLong), "x30");
}

#[test]
fn every_random_tree_is_a_tree() {
    let check = check_memory("recursion", finished_with(|r, data| r.x[0] = tree(data, 0, &|_| true)));
    for place in 0..check.progress().1 {
        let data = check.result(place).unwrap().memory.unwrap().started;
        let mut reached = [0; 32];
        let mut stack = vec![0usize];
        while let Some(at) = stack.pop() {
            reached[at] += 1;
            stack.extend([data[at + 1], data[at + 2]].into_iter().filter(|&child| child != 0).map(usize::from));
        }
        let nodes = (0..32).step_by(3).take_while(|&at| at + 2 < 32 && data[at] != 0).count();
        assert!(reached.iter().all(|&times| times <= 1), "a node reached twice in {data:?}");
        assert_eq!(reached.iter().filter(|&&times| times == 1).count(), nodes, "every node reached once in {data:?}");
    }
}
