//! Which words a typed pattern could be.

use levels::typing::{completing, fits, listed, matching};

const DICTIONARY: &[u8] = b"the\ncat\ngarden\njazz\nlynx\nlink\nwarden\ncot\n";

#[test]
fn a_wild_is_any_letter_but_a_base_one() {
    assert!(fits(b"*ar*en", b"garden") && fits(b"*ar*en", b"warden"));
    assert!(!fits(b"*a**en", b"garden"), "r is a base letter, so it must be typed");
    assert!(fits(b"*at", b"cat"));
    assert!(!fits(b"*at", b"eat"), "nor e");
}

/// A rare letter, or any letter a keyboard types, must be where it's typed; or a wild can
/// stand for it.
#[test]
fn a_typed_letter_must_be_there() {
    assert!(fits(b"*a*z", b"jazz") && fits(b"*a**", b"jazz"));
    assert!(!fits(b"*a*z", b"back"));
    assert!(fits(b"cat", b"cat") && !fits(b"cat", b"cot"));
}

#[test]
fn the_words_come_commonest_first_and_only_their_length() {
    let found: Vec<&[u8]> = matching(DICTIONARY, b"*ar*en").collect();
    assert_eq!(found, [&b"garden"[..], b"warden"]);
    assert_eq!(matching(DICTIONARY, b"*a**").collect::<Vec<_>>(), [&b"jazz"[..]], "cat is shorter, garden longer");
    assert_eq!(matching(DICTIONARY, b"**n*").collect::<Vec<_>>(), [&b"lynx"[..]], "i is a base letter, so link isn't");
    assert_eq!(matching(DICTIONARY, b"*in*").collect::<Vec<_>>(), [&b"link"[..]]);
    assert_eq!(matching(DICTIONARY, b"").count(), 0, "nothing typed fits nothing");
    assert_eq!(matching(b"jazz\r\nlink\r\n", b"*a**").count(), 1, "Windows line ends too");
}

/// The user's example: "*ro*r" could be the start of "program", so it's offered early.
#[test]
fn longer_words_it_could_start_come_after_those_it_could_be() {
    let dictionary = b"the\nprogram\nerror\nprior\nproper\n";
    let found: Vec<(&[u8], bool)> = listed(dictionary, b"*ro*r").collect();
    assert_eq!(found, [(&b"program"[..], false)]);
    assert_eq!(listed(b"cat\ncats\n", b"*at").collect::<Vec<_>>(), [(&b"cat"[..], true), (b"cats", false)], "whole ones first");
    assert_eq!(completing(dictionary, b"").count(), 0, "nothing typed starts nothing");
    assert_eq!(completing(dictionary, b"*r").count(), 3, "program, prior and proper: e is a base letter");
}

#[test]
fn a_word_isnt_its_own_completion() {
    assert_eq!(completing(b"cat\ncats\n", b"*at").collect::<Vec<_>>(), [&b"cats"[..]]);
}

mod user_words {
    use levels::typing::{known, listed_with, stripped};

    const DICTIONARY: &[u8] = b"the\nthen\nkit\n";
    const USER: &[u8] = b"kitsune\nthey'd\n";

    fn listed(typed: &[u8]) -> Vec<(String, bool)> {
        listed_with(USER, DICTIONARY, typed).map(|(word, whole)| (String::from_utf8(word.to_vec()).unwrap(), whole)).collect()
    }

    /// The user's choice: their own words first, those it could be before those it could
    /// start, so a word typed whole is never behind a longer one.
    #[test]
    fn the_users_words_come_first_of_each_kind() {
        assert_eq!(listed(b"kit"), [("kit".into(), true), ("kitsune".into(), false)]);
        assert_eq!(listed(b"kitsune"), [("kitsune".into(), true)]);
        assert_eq!(listed(b"the"), [("the".into(), true), ("they'd".into(), false), ("then".into(), false)]);
    }

    #[test]
    fn a_pattern_both_have_whole_gives_the_users_first() {
        let both: Vec<&[u8]> = listed_with(b"pub\n", b"cub\n", b"*ub").map(|(word, _)| word).collect();
        assert_eq!(both, [&b"pub"[..], b"cub"]);
    }

    /// The user's choice: punctuation stripped, only from the ends.
    #[test]
    fn a_word_is_kept_without_the_punctuation_around_it() {
        assert_eq!(stripped(b"kitsune."), Some(&b"kitsune"[..]));
        assert_eq!(stripped(b"(\"aki\")"), Some(&b"aki"[..]));
        assert_eq!(stripped(b"they'd"), Some(&b"they'd"[..]), "inside, it's part of the word");
        assert_eq!(stripped(b"r2d2"), Some(&b"r2d2"[..]));
        assert_eq!(stripped(b"42."), None, "no letters, no word");
        assert_eq!(stripped(b"..."), None);
    }

    #[test]
    fn a_word_is_known_only_whole() {
        assert!(known(DICTIONARY, b"then") && known(USER, b"kitsune"));
        assert!(!known(DICTIONARY, b"th") && !known(DICTIONARY, b"t*e"), "not a start, nor a pattern");
    }
}
