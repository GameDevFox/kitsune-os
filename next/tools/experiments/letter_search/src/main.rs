//! Which letters to give the controller's buttons for typing words: every set of 8 base
//! letters scored by simulating typing over a dictionary, then the rare layer, then how sure
//! the ranking is. See "Typing words with a controller" in `docs/vision.md`.
//!
//!     cargo run --release --target $(rustc -vV | sed -n 's/host: //p') -- <command> <dictionary> [other lists...]
//!
//! The dictionary is the list the Pi's `words` file comes from, giving the words that can be
//! listed and their order; each list after it weighs them by its own counts, the first being
//! the one sets are ranked by. With no lists, the dictionary's own counts weigh them. Commands: `check` scores the unofficial set word by word, `search` every set,
//! `rare` the rare layer for the base sets given after `--`, `rescue` the same with the layer
//! typed only on words it rescues, and `bootstrap` how sure the
//! ranking of those sets is, the first given being the one the others are measured from.

mod bootstrap;
mod corpus;
mod fx;
mod model;
mod rare;
mod rescue;
mod search;

use model::{mask, Evaluator};

/// The unofficial base set, to compare against.
const UNOFFICIAL: &str = "aehnorst";
/// Words to show the costs of, from common to rare.
const SHOWN: [&str; 8] = ["the", "cat", "jazz", "camp", "program", "garden", "together", "lamp"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [command, dictionary, rest @ ..] = args.as_slice() else {
        eprintln!("usage: letter_search <check|search|rare|bootstrap> <dictionary> [other lists...] [-- base sets...]");
        std::process::exit(2);
    };
    let (others, bases) = rest.split_at(rest.iter().position(|arg| arg == "--").unwrap_or(rest.len()));
    let bases: Vec<u32> = bases.iter().skip(1).map(|letters| mask(letters)).collect();
    let lists = if others.is_empty() { std::slice::from_ref(dictionary) } else { others };
    let (corpus, held) = corpus::load(dictionary, lists);
    eprintln!("{} words; the lists' use the dictionary holds: {held:.3?}", corpus.words.len());
    match command.as_str() {
        "check" => check(&corpus),
        "search" => search::run(&corpus),
        "rare" => bases.iter().for_each(|&base| rare::run(&corpus, base)),
        "rescue" => bases.iter().for_each(|&base| rescue::run(&corpus, base)),
        "bootstrap" => bootstrap::run(&corpus, &bases),
        _ => eprintln!("no command {command}"),
    }
}

fn check(corpus: &model::Corpus) {
    let mut costs = Vec::new();
    Evaluator::default().costs(corpus, mask(UNOFFICIAL), &mut costs);
    for word in SHOWN {
        let letters: Vec<u8> = word.bytes().map(|byte| byte - b'a').collect();
        match corpus.words.iter().position(|each| *each == letters) {
            Some(at) => println!("{word:10} {:?}", costs[at]),
            None => println!("{word:10} not in the dictionary"),
        }
    }
    for list in 0..corpus.weights[0].len() {
        println!("list {list}: {:?}", model::score(corpus, &costs, list));
    }
}

#[cfg(test)]
mod tests {
    use super::model::*;

    fn corpus(words: &[&str]) -> Corpus {
        Corpus { words: words.iter().map(|word| word.bytes().map(|byte| byte - b'a').collect()).collect(), weights: words.iter().map(|_| vec![1.0]).collect() }
    }

    #[test]
    fn a_word_is_picked_once_its_on_the_first_page_and_all_of_its_length_come_first() {
        let corpus = corpus(&["cat", "bat", "cats", "car"]);
        let mut costs = Vec::new();
        Evaluator::default().costs(&corpus, mask("aehnorst"), &mut costs);
        assert_eq!(costs[0], Cost { early: 1.0 + PICK, full: 3.0 + PICK, rank: 0 }, "cat: listed after one letter");
        assert_eq!(costs[1].rank, 1, "bat: second of *at");
        assert_eq!(costs[2].early, 1.0 + PICK, "cats: still on the first page");
    }

    #[test]
    fn words_of_the_length_typed_come_before_longer_ones() {
        // Eight of *a fill the first page, so "bats" isn't on it until a third letter.
        let words = ["ba", "ca", "da", "fa", "ga", "ia", "ja", "ka", "bats"];
        let corpus = corpus(&words);
        let mut costs = Vec::new();
        Evaluator::default().costs(&corpus, mask("aehnorst"), &mut costs);
        assert_eq!(costs[8].early, 3.0 + PICK);
    }

    #[test]
    fn a_word_past_the_first_page_takes_flicks_or_more_letters() {
        // Nine words of *a before "pa", so it's on the second page once typed.
        let mut words: Vec<String> = (b'b'..=b'm').filter(|&letter| !b"aehnorst".contains(&letter)).take(9).map(|letter| format!("{}a", letter as char)).collect();
        words.push("pa".to_string());
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let corpus = corpus(&words);
        let mut costs = Vec::new();
        Evaluator::default().costs(&corpus, mask("aehnorst"), &mut costs);
        assert_eq!(costs[9].rank, 9);
        assert_eq!(costs[9].full, 2.0 + FLICK + PICK);
        assert_eq!(costs[9].early, costs[9].full, "no shorter typing helps");
    }
}
