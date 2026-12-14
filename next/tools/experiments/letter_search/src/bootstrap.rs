//! How sure the ranking of base sets is: the dictionary's words resampled, each weighted by a
//! draw from Poisson(1) as well as its use, a thousand times, the sets ranked each time. A set
//! that's best in most draws is best for a reason, not by which words happened to be listed.

use crate::model::{letters, Corpus, Evaluator};

const DRAWS: usize = 1000;
const SEED: u64 = 0x2026_1212;
/// e to the minus 1, for Knuth's way of drawing from Poisson(1).
const POISSON_LIMIT: f64 = 0.367_879_441_171_442_3;

/// xorshift64*, enough for resampling, and the same every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn poisson(&mut self) -> f64 {
        let (mut count, mut product) = (0.0, self.next());
        while product > POISSON_LIMIT {
            count += 1.0;
            product *= self.next();
        }
        count
    }
}

pub fn run(corpus: &Corpus, bases: &[u32]) {
    let mut evaluator = Evaluator::default();
    let costs: Vec<Vec<f64>> = bases
        .iter()
        .map(|&base| {
            let mut costs = Vec::new();
            evaluator.costs(corpus, base, &mut costs);
            costs.iter().map(|cost| cost.early).collect()
        })
        .collect();
    let lengths: Vec<f64> = corpus.words.iter().map(|word| word.len() as f64).collect();
    let mut random = Random(SEED);
    let (mut wins, mut places) = (vec![0usize; bases.len()], vec![0usize; bases.len()]);
    let mut gaps: Vec<Vec<f64>> = vec![Vec::new(); bases.len()];
    for _ in 0..DRAWS {
        let weights: Vec<f64> = corpus.weights.iter().map(|weights| weights[0] * random.poisson()).collect();
        let letters_typed: f64 = weights.iter().zip(&lengths).map(|(weight, length)| weight * length).sum();
        let scores: Vec<f64> = costs.iter().map(|costs| costs.iter().zip(&weights).map(|(cost, weight)| cost * weight).sum::<f64>() / letters_typed).collect();
        let mut order: Vec<usize> = (0..bases.len()).collect();
        order.sort_by(|&a, &b| scores[a].total_cmp(&scores[b]));
        wins[order[0]] += 1;
        order.iter().enumerate().for_each(|(place, &index)| places[index] += place + 1);
        (0..bases.len()).for_each(|index| gaps[index].push(scores[index] - scores[0]));
    }
    println!("letters    best in  mean place  presses a letter more than the first given, 95% of draws");
    for (index, &base) in bases.iter().enumerate() {
        let gap = &mut gaps[index];
        gap.sort_by(f64::total_cmp);
        let (low, high) = (gap[DRAWS * 25 / 1000], gap[DRAWS * 975 / 1000]);
        println!("{}  {:6.1}%  {:10.2}  {low:+.4} to {high:+.4}", letters(base), 100.0 * wins[index] as f64 / DRAWS as f64, places[index] as f64 / DRAWS as f64);
    }
}
