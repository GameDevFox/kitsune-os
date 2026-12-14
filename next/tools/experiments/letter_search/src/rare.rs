//! The rare layer: with LT held, the buttons give 8 more letters, typed as themselves as Aki
//! coaches, so a word with one is listed only with words that have it there too. For a base
//! set, every rare set from the 18 letters left is scored, 43,758 of them, against none.
//! A rare letter typed is a press like any other, LT being held with it; `EXTRA` charges more.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

use crate::fx::Fx;
use crate::model::{code, key, letters, presses, with, Corpus, Cost, Evaluator, Score, PAGE, PICK};
use crate::search::combinations;

const SIZE: u32 = 8;
const CHUNK: usize = 64;
const TOP: usize = 10;
/// How often to say how far it's got, in sets.
const PROGRESS_EVERY: usize = CHUNK * 8;
/// The rare sets compared beside the best: the unofficial one, and its close rival.
const KNOWN: [&str; 2] = ["bjkvwxyz", "bjkpqvxz"];

/// The words under one base set, grouped as the list finds them, each group commonest first.
pub struct Groups {
    base: u32,
    /// Words of a length and pattern.
    exact: HashMap<u128, Vec<u32>, Fx>,
    /// Longer words starting with a pattern.
    longer: HashMap<u128, Vec<u32>, Fx>,
    /// Each word's place in the longer group of each of its prefixes.
    places: Vec<Vec<u32>>,
    /// Each word's letters, as a mask.
    masks: Vec<u32>,
    pub plain: Vec<Cost>,
}

impl Groups {
    pub fn new(corpus: &Corpus, base: u32) -> Self {
        let mut groups = Groups { base, exact: HashMap::default(), longer: HashMap::default(), places: Vec::new(), masks: Vec::new(), plain: Vec::new() };
        for (index, word) in corpus.words.iter().enumerate() {
            let mut start = 0;
            let mut places = Vec::new();
            for (place, &letter) in word.iter().enumerate() {
                start = with(start, place, code(letter, base));
                if place + 1 < word.len() {
                    let group = groups.longer.entry(key(start, place + 1)).or_default();
                    places.push(group.len() as u32);
                    group.push(index as u32);
                }
            }
            groups.exact.entry(key(start, word.len())).or_default().push(index as u32);
            groups.places.push(places);
            groups.masks.push(word.iter().fold(0, |mask, &letter| mask | 1 << letter));
        }
        Evaluator::default().costs(corpus, base, &mut groups.plain);
        groups
    }

    /// A word's cost with `rare` typed as themselves, each press costing `extra` more.
    pub fn cost(&self, corpus: &Corpus, index: usize, rare: u32, extra: f64) -> Cost {
        if self.masks[index] & rare == 0 {
            return self.plain[index];
        }
        let word = &corpus.words[index];
        // Another word fits where this one has a rare letter only if it has it there too.
        let agrees = |other: u32, typed: usize| word[..typed].iter().zip(&corpus.words[other as usize]).all(|(&letter, &theirs)| rare >> letter & 1 == 0 || letter == theirs);
        let (mut start, mut early, mut spent) = (0, None, 0.0);
        for (place, &letter) in word.iter().enumerate() {
            start = with(start, place, code(letter, self.base));
            spent += 1.0 + if rare >> letter & 1 == 1 { extra } else { 0.0 };
            let typed = place + 1;
            if typed == word.len() {
                break;
            }
            let exact = self.exact.get(&key(start, typed)).map_or(0, |group| group.iter().filter(|&&other| agrees(other, typed)).count() as u32);
            let group = &self.longer[&key(start, typed)];
            let mine = self.places[index][place] as usize;
            let before = group[..mine].iter().filter(|&&other| agrees(other, typed)).take(PAGE as usize).count() as u32;
            if early.is_none() && exact + before < PAGE {
                early = Some(spent);
            }
        }
        let group = &self.exact[&key(start, word.len())];
        let rank = group.iter().take_while(|&&other| other as usize != index).filter(|&&other| agrees(other, word.len())).count() as u32;
        let full = spent + presses(0, rank);
        let early = early.map_or(if rank < PAGE { spent + PICK } else { full }, |spent| spent + PICK);
        Cost { early, full, rank }
    }

    /// Whether the word has any of `rare`.
    pub fn has(&self, index: usize, rare: u32) -> bool {
        self.masks[index] & rare != 0
    }

    pub fn costs(&self, corpus: &Corpus, rare: u32, extra: f64) -> Vec<Cost> {
        (0..corpus.words.len()).map(|index| self.cost(corpus, index, rare, extra)).collect()
    }
}

/// The 18 letters a base set leaves, as masks of 8 of them.
pub fn rare_sets(base: u32) -> Vec<u32> {
    let left: Vec<u8> = (0..26).filter(|&letter| base >> letter & 1 == 0).collect();
    combinations(SIZE, left.len() as u32).into_iter().map(|pick| left.iter().enumerate().filter(|&(at, _)| pick >> at & 1 == 1).fold(0, |mask, (_, &letter)| mask | 1 << letter)).collect()
}

fn show(name: &str, rare: u32, scores: &[Score]) {
    let others: Vec<String> = scores[1..].iter().map(|score| format!("{:.4}", score.early)).collect();
    println!("{name:10} {}  {:.4} {:.4} {:.3} {:.3} | {}", letters(rare), scores[0].early, scores[0].full, scores[0].first, scores[0].page, others.join("  "));
}

pub fn run(corpus: &Corpus, base: u32) {
    let groups = Groups::new(corpus, base);
    let sets = rare_sets(base);
    let lists = corpus.weights[0].len();
    let scores = |rare: u32, extra: f64| -> Vec<Score> {
        let costs = groups.costs(corpus, rare, extra);
        (0..lists).map(|list| crate::model::score(corpus, &costs, list)).collect()
    };
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::new());
    let started = std::time::Instant::now();
    thread::scope(|scope| {
        for _ in 0..crate::model::threads() {
            scope.spawn(|| loop {
                let start = next.fetch_add(CHUNK, Ordering::Relaxed);
                if start >= sets.len() {
                    break;
                }
                let mine: Vec<(u32, f64)> = sets[start..(start + CHUNK).min(sets.len())].iter().map(|&rare| (rare, scores(rare, 0.0)[0].early)).collect();
                results.lock().unwrap().extend(mine);
                if start % PROGRESS_EVERY == 0 && start > 0 {
                    let seconds = started.elapsed().as_secs_f64();
                    let left = seconds / start as f64 * (sets.len() - start) as f64;
                    eprintln!("{start} of {} rare sets, {:.0} a second, about {:.0} minutes left", sets.len(), start as f64 / seconds, left / 60.0);
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by(|a, b| a.1.total_cmp(&b.1));
    println!("base {}: rare sets, typed as themselves\n{:10} letters   early   full  first   page | other lists: early", letters(base), "");
    show("none", 0, &scores(0, 0.0));
    for (place, &(rare, _)) in results.iter().take(TOP).enumerate() {
        show(&format!("{}", place + 1), rare, &scores(rare, 0.0));
    }
    for known in KNOWN {
        let rare = crate::model::mask(known);
        if rare & base == 0 {
            let place = results.iter().position(|&(each, _)| each == rare).map_or(0, |at| at + 1);
            show(&format!("#{place}"), rare, &scores(rare, 0.0));
        }
    }
    let best = results[0].0;
    println!("With LT costing a press more, the best: {:.4}, against none: {:.4}", scores(best, 1.0)[0].early, scores(0, 1.0)[0].early);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::mask;

    fn corpus(words: &[&str]) -> Corpus {
        Corpus { words: words.iter().map(|word| word.bytes().map(|byte| byte - b'a').collect()).collect(), weights: words.iter().map(|_| vec![1.0]).collect() }
    }

    #[test]
    fn a_rare_letter_typed_lists_only_words_with_it_there() {
        let corpus = corpus(&["bat", "cat", "bats", "cats"]);
        let groups = Groups::new(&corpus, mask("aehnorst"));
        let plain = groups.costs(&corpus, 0, 0.0);
        let mut evaluated = Vec::new();
        Evaluator::default().costs(&corpus, mask("aehnorst"), &mut evaluated);
        assert_eq!(plain, evaluated, "with no rare letters, as the plain model");
        assert_eq!(plain[1].rank, 1, "cat: after bat");
        let rare = groups.costs(&corpus, mask("c"), 0.0);
        assert_eq!(rare[1].rank, 0, "cat: alone once c is typed");
        assert_eq!(rare[0], plain[0], "bat has no rare letter");
        assert_eq!(groups.costs(&corpus, mask("c"), 1.0)[1].full, rare[1].full + 1.0, "LT charged once");
    }
}
