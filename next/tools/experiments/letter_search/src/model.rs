//! How many presses a word takes to type and pick, simulated exactly as the Pi lists words:
//! those the typed pattern could be, of its length, then longer ones it could be the start of,
//! each commonest first, eight to a page (`levels::typing`). A base letter is typed as itself
//! and any other with the wild, which never stands for a base letter.
//!
//! Two typists: one who picks the word as soon as it's on the first page, which completion
//! allows, and one who types it all, then turns to its page. Picking is two presses, pulling RT
//! and the word's code; turning a page is one.

use std::collections::HashMap;

use crate::fx::Fx;

/// A letter's code: 0 to 25, and the wild.
pub const WILD: u8 = 26;
/// The words to a page.
pub const PAGE: u32 = 8;
/// Pulling RT, then the word's code.
pub const PICK: f64 = 2.0;
/// Flicking the right stick for the next page.
pub const FLICK: f64 = 1.0;
/// CPUs left free for the desktop, the user's ask.
const SPARE_CPUS: usize = 4;

/// How many threads to search with: all the CPUs but the spare ones.
pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from).saturating_sub(SPARE_CPUS).max(1)
}

/// The longest word kept, so a pattern fits in 120 bits, 5 to a letter.
pub const LONGEST: usize = 24;
const BITS: u32 = 5;
const LENGTH_SHIFT: u32 = 120;

/// The dictionary, commonest first, each word's letters as codes, and its weight in each list
/// it's scored by: how often it's used.
pub struct Corpus {
    pub words: Vec<Vec<u8>>,
    pub weights: Vec<Vec<f64>>,
}

/// What a word costs under one set of base letters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cost {
    /// Picked as soon as it's on the first page.
    pub early: f64,
    /// Typed all, then turned to.
    pub full: f64,
    /// Its place among the words of its length that its whole pattern could be.
    pub rank: u32,
}

/// What a set of base letters scores over a list, weighted by use.
#[derive(Clone, Copy, Debug, Default)]
pub struct Score {
    /// Presses per letter typed, for each typist.
    pub early: f64,
    pub full: f64,
    /// The share of words first in their list once typed, and on its first page.
    pub first: f64,
    pub page: f64,
}

/// A pattern of `length` letters, as a map key.
pub fn key(pattern: u128, length: usize) -> u128 {
    pattern | (length as u128) << LENGTH_SHIFT
}

/// A letter's code in a pattern under `base`, a mask of letters.
pub fn code(letter: u8, base: u32) -> u128 {
    u128::from(if base >> letter & 1 == 1 { letter } else { WILD })
}

/// Adds the letter at `place` to a pattern.
pub fn with(pattern: u128, place: usize, code: u128) -> u128 {
    pattern | code << (BITS * place as u32)
}

pub fn pattern(word: &[u8], base: u32) -> u128 {
    word.iter().enumerate().fold(0, |pattern, (place, &letter)| with(pattern, place, code(letter, base)))
}

/// The presses for a word typed to `typed` letters and picked from `place` on the list.
pub fn presses(typed: usize, place: u32) -> f64 {
    typed as f64 + f64::from(place / PAGE) * FLICK + PICK
}

/// Works out costs, keeping its maps between sets so they aren't made afresh.
#[derive(Default)]
pub struct Evaluator {
    /// Words of a length with a pattern, as counted so far.
    exact: HashMap<u128, u32, Fx>,
    /// Longer words starting with a pattern, as counted so far.
    longer: HashMap<u128, u32, Fx>,
    ranks: Vec<u32>,
}

impl Evaluator {
    /// Each word's cost under `base`.
    pub fn costs(&mut self, corpus: &Corpus, base: u32, out: &mut Vec<Cost>) {
        self.exact.clear();
        self.longer.clear();
        self.ranks.clear();
        // Words of the same length and pattern come first on the list, all of them.
        for word in &corpus.words {
            let count = self.exact.entry(key(pattern(word, base), word.len())).or_default();
            self.ranks.push(*count);
            *count += 1;
        }
        out.clear();
        for (word, &rank) in corpus.words.iter().zip(&self.ranks) {
            let mut start = 0;
            let mut early = None;
            for (place, &letter) in word.iter().enumerate() {
                start = with(start, place, code(letter, base));
                let typed = place + 1;
                if typed == word.len() {
                    break;
                }
                let prefix = key(start, typed);
                let exact = self.exact.get(&prefix).copied().unwrap_or(0);
                let before = self.longer.entry(prefix).or_default();
                if early.is_none() && exact + *before < PAGE {
                    early = Some(typed);
                }
                *before += 1;
            }
            let full = presses(word.len(), rank);
            let early = early.map_or(if rank < PAGE { presses(word.len(), 0) } else { full }, |typed| presses(typed, 0));
            out.push(Cost { early, full, rank });
        }
    }
}

/// What `costs` add up to over the list with weights `list`.
pub fn score(corpus: &Corpus, costs: &[Cost], list: usize) -> Score {
    let (mut letters, mut sum) = (0.0, Score::default());
    for ((word, cost), weights) in corpus.words.iter().zip(costs).zip(&corpus.weights) {
        let weight = weights[list];
        letters += weight * word.len() as f64;
        sum.early += weight * cost.early;
        sum.full += weight * cost.full;
        sum.first += weight * f64::from(u8::from(cost.rank == 0));
        sum.page += weight * f64::from(u8::from(cost.rank < PAGE));
    }
    let total: f64 = corpus.weights.iter().map(|weights| weights[list]).sum();
    Score { early: sum.early / letters, full: sum.full / letters, first: sum.first / total, page: sum.page / total }
}

/// The mask of `letters`.
pub fn mask(letters: &str) -> u32 {
    letters.bytes().fold(0, |mask, letter| mask | 1 << (letter - b'a'))
}

pub fn letters(mask: u32) -> String {
    (0..26u8).filter(|&letter| mask >> letter & 1 == 1).map(|letter| char::from(b'a' + letter)).collect()
}
