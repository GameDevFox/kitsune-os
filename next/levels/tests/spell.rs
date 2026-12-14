//! Aki's coaching for a word to type, a press at a time: "The words lesson" in
//! `docs/vision.md`. A letter's place is its button's in `actions::letters`: A, B, X, Y, then
//! down, right, left and up; a code's is its place on the page, as `BUTTONS` orders them.

use levels::lesson::Spelling;
use levels::spell::{coach, write_hint, Hint};

const fn spelling(early: bool, shifted: bool, menu: bool) -> Spelling {
    Spelling { words: &[], coached: true, early, shifted, menu }
}

/// Where the word is in the list, the page showing, and whether it may be picked early.
fn hint(word: &str, typed: &str, found: Option<usize>, page: usize, early: bool) -> Hint {
    coach(word.as_bytes(), typed.as_bytes(), found, page, &spelling(early, false, false))
}

/// The same, on a step for LT's shifted letters.
fn shifted(word: &str, typed: &str) -> Hint {
    coach(word.as_bytes(), typed.as_bytes(), None, 0, &spelling(false, true, false))
}

#[test]
fn each_next_letter_is_its_button_or_the_wild() {
    assert_eq!(hint("the", "", None, 0, false), Hint::Base(7), "t is up");
    assert_eq!(hint("the", "t", Some(0), 0, false), Hint::Wild, "h has no button, though the's listed already");
    assert_eq!(hint("one", "o", None, 0, false), Hint::Base(4), "n is down");
    assert_eq!(hint("map", "", None, 0, false), Hint::Wild, "m is shifted, but this step isn't for those");
    assert_eq!(hint("cat", "c", None, 0, false), Hint::Base(0), "any letter typed as itself is fine, as a keyboard can");
}

#[test]
fn on_a_step_for_them_a_shifted_letter_is_typed_with_lt() {
    assert_eq!(shifted("map", ""), Hint::Shifted(6), "m is Left, held with LT");
    assert_eq!(shifted("map", "ma"), Hint::Shifted(7), "p is Up");
    assert_eq!(shifted("map", "*a"), Hint::Shifted(7), "a wild for one is fine");
    assert_eq!(shifted("the", "t"), Hint::Wild, "h is neither");
}

#[test]
fn a_letter_that_isnt_the_words_is_erased() {
    assert_eq!(hint("cat", "*e", None, 0, false), Hint::Erase);

    assert_eq!(hint("cat", "*at*", None, 0, false), Hint::Erase, "one too many");
    assert_eq!(hint("the", "*", None, 0, false), Hint::Erase, "t has a button, so a wild isn't it");
}

#[test]
fn a_typed_word_is_picked_on_its_page_or_the_page_turned_to_it() {
    assert_eq!(hint("cat", "*at", Some(0), 0, false), Hint::Pick(0));
    assert_eq!(hint("camp", "*a**", Some(13), 0, false), Hint::Turn(true));
    assert_eq!(hint("camp", "*a**", Some(13), 1, false), Hint::Pick(5));
    assert_eq!(hint("camp", "*a**", Some(13), 2, false), Hint::Turn(false));
}

#[test]
fn picking_early_waits_for_a_step_that_teaches_it() {
    assert_eq!(hint("program", "*ro*r", Some(0), 0, true), Hint::Pick(0));
    assert_eq!(hint("program", "*ro*r", Some(0), 0, false), Hint::Base(0), "a, on A, is next");
    assert_eq!(hint("program", "*ro*r", Some(9), 0, true), Hint::Base(0), "not on this page: type on");
}

#[test]
fn hints_name_the_letter_and_the_button() {
    let said = |hint: Hint, word: &str, typed: &str| {
        let mut out = String::new();
        write_hint(hint, word.as_bytes(), typed.as_bytes(), &mut out).unwrap();
        out
    };
    assert_eq!(said(Hint::Base(7), "the", ""), "t has a button: press {Up}.");
    assert_eq!(said(Hint::Wild, "the", "t"), "h has no button: press {RB}, the wild.");
    assert_eq!(said(Hint::Wild, "program", ""), "For p, press {RB}, the wild.", "p is on LT, so it has a button");
    assert_eq!(said(Hint::Shifted(6), "map", ""), "m is on {LT}: hold it and press {Left}.");
    assert_eq!(said(Hint::Pick(5), "camp", "*a**"), "There it is! Hold {RT} and press {Down} by \"camp\".");
    assert_eq!(said(Hint::Turn(true), "camp", "*a**"), "It's further on: flick {RS} down for the next page.");
}

/// The wild menu's step: a letter with no button is spelled from the menu, by its code.
#[test]
fn on_a_step_for_the_menu_a_letter_with_no_button_is_its_code() {
    let menu = |typed: &str, found| coach(b"aki", typed.as_bytes(), found, 0, &spelling(false, false, true));
    assert_eq!(menu("a", None), Hint::Menu([1, 2, 0], 2), "k: B then X");
    assert_eq!(menu("ak", None), Hint::Base(2), "i has a button");
    assert_eq!(menu("aki", Some(0)), Hint::Pick(0), "spelled out, it's listed first");
    assert_eq!(coach(b"map", b"ma", None, 0, &spelling(false, true, true)), Hint::Shifted(7), "a shifted letter is still LT's");
    let mut out = String::new();
    write_hint(Hint::Menu([1, 2, 0], 2), b"aki", b"a", &mut out).unwrap();
    assert_eq!(out, "For k, hold {RB} and press {B} then {X}.");
    out.clear();
    write_hint(Hint::Menu([7, 7, 0], 3), b"a|", b"a", &mut out).unwrap();
    assert_eq!(out, "For |, hold {RB} and press {Right} then {Right} then {A}.");
}
