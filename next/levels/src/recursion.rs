//! Recursion, World 8's last level: add up a tree in memory. Each node is 3 bytes, its value,
//! then where its left and right children start, from x0, or 0 for none, as the root's at 0
//! and so is no one's child. A function that adds a node to both its subtrees, each by calling
//! itself, is the short way; it has to keep x30 and what it's added so far on the stack, as
//! every call has its own.

use protocol::{Eyes, Mouth};

use crate::check::{CaseResult, Ran};
use crate::memory::{bytes, MemoryCases};
use crate::pitfalls::{Pitfall, Results};
use crate::{below, Answer, Data, Inputs, Level, Line, Random, DATA_ADDRESS, DATA_BYTES, RANDOM_CASES};

const NODE_BYTES: usize = 3;
const LEFT: usize = 1;
const RIGHT: usize = 2;
/// As many as fit.
const MOST_NODES: usize = DATA_BYTES / NODE_BYTES;
/// Values stay small, so the sums are easy to check by eye.
const LARGEST_VALUE: u64 = 50;
const FILLER: u8 = 0;

fn inputs(_: &mut dyn Random) -> Inputs {
    let mut inputs = [0; crate::INPUT_REGISTERS];
    inputs[0] = DATA_ADDRESS;
    inputs
}

/// A tree of 1 to `MOST_NODES` nodes, each new one hung from a random free child slot.
fn random_tree(_: &Inputs, random: &mut dyn Random) -> Data {
    let mut data = [FILLER; DATA_BYTES];
    let count = 1 + below(random, MOST_NODES as u64) as usize;
    for node in 0..count {
        let start = node * NODE_BYTES;
        data[start] = 1 + below(random, LARGEST_VALUE) as u8;
        if node > 0 {
            // Every node so far has two slots; one is free, as there are fewer edges than slots.
            let slots = node * 2;
            let mut slot = below(random, slots as u64) as usize;
            while data[slot / 2 * NODE_BYTES + LEFT + slot % 2] != 0 {
                slot = (slot + 1) % slots;
            }
            data[slot / 2 * NODE_BYTES + LEFT + slot % 2] = start as u8;
        }
    }
    data
}

/// The sum of the tree under the node at `start`, taking each child only if `follow` says.
fn sum(data: &Data, start: usize, follow: &dyn Fn(usize) -> bool, depth: usize) -> u64 {
    if start + NODE_BYTES > DATA_BYTES || depth > MOST_NODES {
        return 0;
    }
    let child = |side: usize| {
        let at = usize::from(data[start + side]);
        if at == 0 || !follow(side) { 0 } else { sum(data, at, follow, depth + 1) }
    };
    u64::from(data[start]) + child(LEFT) + child(RIGHT)
}

fn answer(_: &Inputs) -> Answer {
    [0; crate::MOST_COMPARED]
}

fn from_bytes(_: &Inputs, data: &Data) -> Answer {
    [sum(data, 0, &|_| true, 0), 0, 0, 0]
}

fn started(case: &CaseResult) -> Data {
    case.memory.map_or([0; DATA_BYTES], |memory| memory.started)
}

fn got(results: &Results, case: &CaseResult) -> Option<u64> {
    case.got(results.level).map(|got| got[0])
}

fn one_side(results: &Results, side: usize) -> bool {
    results.every_failure(|case| got(results, case) == Some(sum(&started(case), 0, &|followed| followed == side, 0)))
}

/// Shows the tree's nodes as they're filled.
fn shown(_: &Inputs) -> usize {
    DATA_BYTES - DATA_BYTES % NODE_BYTES
}

/// A node alone; a line down the left; one down the right; and both sides, two deep.
const EDGE_CASES: [Inputs; 4] = [[DATA_ADDRESS, 0, 0, 0, 0, 0, 0, 0]; 4];

static MEMORY: MemoryCases = MemoryCases {
    edge: &[
        bytes(&[7, 0, 0], FILLER),
        bytes(&[1, 3, 0, 2, 6, 0, 3, 0, 0], FILLER),
        bytes(&[1, 0, 3, 2, 0, 6, 3, 0, 0], FILLER),
        bytes(&[10, 3, 6, 20, 9, 12, 30, 15, 0, 1, 0, 0, 2, 0, 0, 3, 0, 0], FILLER),
    ],
    random: random_tree,
    wanted: None,
    answer: Some(from_bytes),
    shown,
};

pub static RECURSION: Level = Level {
    name: "recursion",
    title: "Recursion: add up a tree",
    goal: "x0 points at a tree's root: return the sum of its values.",
    lines: &[
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"A tree! Each node is 3 bytes: its", b"value, then where its left and right", b"children start, counted from x0."] },
        Line { eyes: Eyes::Open, mouth: Mouth::Open, text: &[b"0 means no child: the root is at 0,", b"so it can't be anyone's child.", b"Return the sum of every value."] },
        Line { eyes: Eyes::Happy, mouth: Mouth::Smile, text: &[b"A tree's sum is its root's value,", b"plus its left subtree's sum, plus", b"its right one's. Each subtree is a", b"tree too: your program can call", b"itself on it, with bl 0!"] },
        Line { eyes: Eyes::Sparkle, mouth: Mouth::Grin, text: &[b"Tip: each call needs its own x30 and", b"its own sum so far. Keep them on the", b"stack: stp x30, x19, [sp, #-16]!", b"saves two, ldp x30, x19, [sp], #16", b"takes them back."] },
    ],
    input_count: 1,
    starting: &[],
    compared: &[0],
    edge_cases: &EDGE_CASES,
    random_cases: RANDOM_CASES,
    inputs,
    answer,
    pitfalls: &[
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: |results| one_side(results, LEFT), says: |_, out| out.write_str("That's only down the left. The right child needs adding too: another call.") },
        Pitfall { eyes: Eyes::Embarrassed, mouth: Mouth::Pout, applies: |results| one_side(results, RIGHT), says: |_, out| out.write_str("That's only down the right. The left child needs adding too: another call.") },
        Pitfall {
            eyes: Eyes::Open,
            mouth: Mouth::Open,
            applies: |results| results.every_failure(|case| matches!(case.ran, Ran::TooLong | Ran::Crashed(..))),
            says: |_, out| out.write_str("It never got back to the top! Each call's bl writes over x30, so each call has to save its own, on the stack, and take it back before ret."),
        },
    ],
    memory: Some(&MEMORY),
    most_rows: None,
    threads: 1,
    hardware: None,
};
