//! Reading word lists of "word count" a line, commonest first, as Hermit Dave's FrequencyWords
//! (tab or space between) and Peter Norvig's count_1w.txt have them.

use std::collections::HashMap;
use std::fs;

use crate::model::{Corpus, LONGEST};

/// The words a list counts, as `make_words.py` keeps them: letters a to z only.
fn read(path: &str) -> Vec<(String, f64)> {
    let text = fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let word = fields.next()?;
            let count = fields.next()?.parse().ok()?;
            word.bytes().all(|byte| byte.is_ascii_lowercase()).then(|| (word.to_string(), count))
        })
        .collect()
}

/// The dictionary's words, in its order, as the Pi has them, weighted by each list's counts:
/// a word a list doesn't have weighs nothing there. Also, for each list, the share of its use
/// the dictionary holds.
pub fn load(dictionary: &str, lists: &[String]) -> (Corpus, Vec<f64>) {
    let words: Vec<(String, f64)> = read(dictionary).into_iter().filter(|(word, _)| word.len() <= LONGEST).collect();
    let mut weights: Vec<Vec<f64>> = vec![Vec::new(); words.len()];
    let mut held = Vec::new();
    for other in lists {
        let counts: HashMap<String, f64> = read(other).into_iter().collect();
        let total: f64 = counts.values().sum();
        let mut kept = 0.0;
        for ((word, _), weights) in words.iter().zip(&mut weights) {
            let count = counts.get(word).copied().unwrap_or(0.0);
            kept += count;
            weights.push(count);
        }
        held.push(kept / total);
    }
    let words = words.into_iter().map(|(word, _)| word.bytes().map(|byte| byte - b'a').collect()).collect();
    (Corpus { words, weights }, held)
}
