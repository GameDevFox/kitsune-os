//! Every set of 8 base letters from 26, 1,562,275 of them, scored on every list, in parallel.

use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;

use crate::model::{letters, score, Corpus, Evaluator, Score};

const SIZE: u32 = 8;
const ALPHABET: u32 = 26;
/// Sets a thread takes at a time.
const CHUNK: usize = 256;
/// How many of the best to print.
const TOP: usize = 25;

/// Every mask of `size` bits below `bits`, by Gosper's hack: the next larger with as many set.
pub fn combinations(size: u32, bits: u32) -> Vec<u32> {
    let mut all = Vec::new();
    let mut mask: u32 = (1 << size) - 1;
    while mask < 1 << bits {
        all.push(mask);
        let lowest = mask & mask.wrapping_neg();
        let carried = mask + lowest;
        mask = carried | ((mask ^ carried) >> 2) / lowest;
    }
    all
}

/// Every set's scores, on each list.
pub fn score_all(corpus: &Corpus, masks: &[u32]) -> Vec<(u32, Vec<Score>)> {
    let next = AtomicUsize::new(0);
    let results = Mutex::new(Vec::with_capacity(masks.len()));
    let threads = crate::model::threads();
    let lists = corpus.weights[0].len();
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let (mut evaluator, mut costs, mut mine) = (Evaluator::default(), Vec::new(), Vec::new());
                loop {
                    let start = next.fetch_add(CHUNK, Ordering::Relaxed);
                    if start >= masks.len() {
                        break;
                    }
                    for &mask in &masks[start..(start + CHUNK).min(masks.len())] {
                        evaluator.costs(corpus, mask, &mut costs);
                        mine.push((mask, (0..lists).map(|list| score(corpus, &costs, list)).collect()));
                    }
                    if start % (CHUNK * 400) == 0 {
                        eprint!("\r{:.1}%", 100.0 * start as f64 / masks.len() as f64);
                    }
                }
                results.lock().unwrap().extend(mine);
            });
        }
    });
    eprintln!();
    results.into_inner().unwrap()
}

/// Each set's place when ranked by `by`, lowest first, from 0.
fn places(results: &[(u32, Vec<Score>)], by: impl Fn(&[Score]) -> f64) -> Vec<usize> {
    let mut order: Vec<usize> = (0..results.len()).collect();
    order.sort_by(|&a, &b| by(&results[a].1).total_cmp(&by(&results[b].1)));
    let mut place = vec![0; results.len()];
    order.iter().enumerate().for_each(|(at, &index)| place[index] = at);
    place
}

/// Spearman's rank correlation between two rankings.
fn spearman(a: &[usize], b: &[usize]) -> f64 {
    let n = a.len() as f64;
    let squares: f64 = a.iter().zip(b).map(|(&a, &b)| (a as f64 - b as f64).powi(2)).sum();
    1.0 - 6.0 * squares / (n * (n * n - 1.0))
}

pub fn run(corpus: &Corpus) {
    let masks = combinations(SIZE, ALPHABET);
    eprintln!("{} sets", masks.len());
    let results = score_all(corpus, &masks);
    let mut out = std::io::BufWriter::new(std::fs::File::create("search.tsv").expect("search.tsv"));
    for (mask, scores) in &results {
        let fields: Vec<String> = scores.iter().flat_map(|score| [score.early, score.full, score.first, score.page]).map(|value| format!("{value:.5}")).collect();
        let _ = writeln!(out, "{}\t{}", letters(*mask), fields.join("\t"));
    }
    let by_early: Vec<Vec<usize>> = (0..corpus.weights[0].len()).map(|list| places(&results, |scores| scores[list].early)).collect();
    let by_full = places(&results, |scores| scores[0].full);
    for list in 1..by_early.len() {
        println!("Spearman, list 0 against list {list}, picking early: {:.4}", spearman(&by_early[0], &by_early[list]));
    }
    println!("Spearman, picking early against typing all, list 0: {:.4}", spearman(&by_early[0], &by_full));
    let mut order: Vec<usize> = (0..results.len()).collect();
    order.sort_by_key(|&index| by_early[0][index]);
    println!("\nplace  letters    early   full  first   page | other lists: early (place)");
    for &index in order.iter().take(TOP).chain(results.iter().position(|(mask, _)| letters(*mask) == "aehnorst").iter()) {
        let (mask, scores) = &results[index];
        let s = &scores[0];
        let others: Vec<String> = (1..scores.len()).map(|list| format!("{:.4} ({})", scores[list].early, by_early[list][index] + 1)).collect();
        println!("{:5}  {}  {:.4} {:.4} {:.3} {:.3} | {}", by_early[0][index] + 1, letters(*mask), s.early, s.full, s.first, s.page, others.join("  "));
    }
}
