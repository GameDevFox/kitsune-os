//! The rare layer as a rescue, as the user meant it: rare letters, typed only on a word that
//! wouldn't otherwise reach the first page, typed in full or picked early from the longer
//! ones. Every other word is typed with base letters and wilds alone, so the layer costs
//! nothing there. Each rare set is scored by the presses it saves that way, and by the share
//! of those stranded words, by use, it brings onto the first page.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

use crate::model::{letters, mask, threads, Corpus, Cost, PAGE};
use crate::rare::{rare_sets, Groups};

const CHUNK: usize = 64;
const TOP: usize = 15;
/// The rare sets compared beside the best: the unofficial one, and its close rival.
const KNOWN: [&str; 2] = ["bjkvwxyz", "bjkpqvxz"];
/// What holding LT adds to a letter's press: nothing, as it's held with it, then a press.
const EXTRAS: [f64; 2] = [0.0, 1.0];

/// What a rare set does, over one list.
#[derive(Clone, Copy, Default)]
struct Rescue {
    presses: f64,
    /// The share of stranded words' use brought onto the first page.
    rescued: f64,
}

/// Whether a word, typed with base letters and wilds alone, never reaches the first page.
fn stranded(cost: &Cost) -> bool {
    cost.rank >= PAGE && cost.early >= cost.full
}

fn rescue(corpus: &Corpus, groups: &Groups, stranded: &[usize], rare: u32, extra: f64, list: usize) -> Rescue {
    let weight = |index: usize| corpus.weights[index][list];
    let (mut saved, mut rescued, mut total) = (0.0, 0.0, 0.0);
    for &index in stranded {
        total += weight(index);
        if !groups.has(index, rare) {
            continue;
        }
        let plain = groups.plain[index];
        let typed = groups.cost(corpus, index, rare, extra);
        if typed.early < plain.early {
            saved += weight(index) * (plain.early - typed.early);
        }
        if typed.rank < PAGE {
            rescued += weight(index);
        }
    }
    let letters: f64 = corpus.words.iter().enumerate().map(|(index, word)| weight(index) * word.len() as f64).sum();
    let plain: f64 = groups.plain.iter().enumerate().map(|(index, cost)| weight(index) * cost.early).sum();
    Rescue { presses: (plain - saved) / letters, rescued: rescued / total }
}

pub fn run(corpus: &Corpus, base: u32) {
    let groups = Groups::new(corpus, base);
    let stuck: Vec<usize> = (0..corpus.words.len()).filter(|&index| stranded(&groups.plain[index])).collect();
    let lists = corpus.weights[0].len();
    let share: Vec<String> = (0..lists)
        .map(|list| {
            let all: f64 = corpus.weights.iter().map(|weights| weights[list]).sum();
            format!("{:.2}%", 100.0 * stuck.iter().map(|&index| corpus.weights[index][list]).sum::<f64>() / all)
        })
        .collect();
    println!("base {}: {} words never reach the first page, by use on each list {}", letters(base), stuck.len(), share.join(", "));
    let sets = rare_sets(base);
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..threads() {
            scope.spawn(|| loop {
                let start = next.fetch_add(CHUNK, Ordering::Relaxed);
                if start >= sets.len() {
                    break;
                }
                let mine: Vec<(u32, f64)> = sets[start..(start + CHUNK).min(sets.len())].iter().map(|&rare| (rare, rescue(corpus, &groups, &stuck, rare, 0.0, 0).presses)).collect();
                results.lock().unwrap().extend(mine);
            });
        }
    });
    let mut results = results.into_inner().unwrap();
    results.sort_by(|a, b| a.1.total_cmp(&b.1));
    let line = |name: String, rare: u32| {
        let cells: Vec<String> = EXTRAS
            .iter()
            .flat_map(|&extra| (0..lists).map(move |list| (extra, list)))
            .map(|(extra, list)| {
                let found = rescue(corpus, &groups, &stuck, rare, extra, list);
                format!("{:.4} {:5.1}%", found.presses, 100.0 * found.rescued)
            })
            .collect();
        println!("{name:7} {:9} {}", letters(rare), cells.join("  "));
    };
    println!("presses a letter and stranded words rescued, on each list, LT free then a press");
    line("none".to_string(), 0);
    results.iter().take(TOP).enumerate().for_each(|(place, &(rare, _))| line(format!("{}", place + 1), rare));
    for known in KNOWN {
        let rare = mask(known);
        if rare & base == 0 {
            let place = results.iter().position(|&(each, _)| each == rare).map_or(0, |at| at + 1);
            line(format!("#{place}"), rare);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_on_the_first_page_either_way_isnt_stranded() {
        assert!(!stranded(&Cost { early: 3.0, full: 5.0, rank: PAGE + 1 }), "picked early from the longer words");
        assert!(!stranded(&Cost { early: 5.0, full: 5.0, rank: 2 }), "on the first page once typed");
        assert!(stranded(&Cost { early: 6.0, full: 6.0, rank: PAGE }));
    }

    #[test]
    fn only_a_stranded_word_uses_the_layer() {
        // Ten of *a before "ja", so it's on the second page, typed with a wild.
        let words = ["ba", "ca", "da", "fa", "ga", "ia", "ka", "la", "ma", "pa", "ja"];
        let corpus = Corpus { words: words.iter().map(|word| word.bytes().map(|byte| byte - b'a').collect()).collect(), weights: words.iter().map(|_| vec![1.0]).collect() };
        let groups = Groups::new(&corpus, mask("aehnorst"));
        let stuck: Vec<usize> = (0..words.len()).filter(|&index| stranded(&groups.plain[index])).collect();
        assert_eq!(stuck, [8, 9, 10], "ma, pa and ja are past the first page");
        let none = rescue(&corpus, &groups, &stuck, 0, 0.0, 0);
        let j = rescue(&corpus, &groups, &stuck, mask("j"), 0.0, 0);
        assert!((j.rescued - 1.0 / 3.0).abs() < 1e-9, "ja rescued, of three");
        assert!(j.presses < none.presses);
        let b = rescue(&corpus, &groups, &stuck, mask("b"), 0.0, 0);
        assert_eq!((b.presses, b.rescued), (none.presses, 0.0), "ba was on the first page, so b isn't typed");
    }
}
