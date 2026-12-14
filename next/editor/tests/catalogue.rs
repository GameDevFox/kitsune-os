use actions::codes::{two, Codes, BUTTONS};
use editor::catalogue::{choose, codes, layout, on_page, pages, pages_needed, turn, turn_of, Choice, NEXT_PAGE, PREVIOUS_PAGE, SHOWN_AS_ALIASES};
use editor::reference::{entries, CATEGORIES};
use editor::{write_word, Editor, Text};

/// Every code on every page, with what it does.
fn every_choice() -> impl Iterator<Item = (usize, u8, Option<Choice>)> {
    (0..pages()).flat_map(|page| (0..BUTTONS.len()).flat_map(move |first| (0..BUTTONS.len()).map(move |second| (page, two(first, second), choose(page, two(first, second))))))
}

#[test]
fn every_instruction_is_in_one_place_in_its_own_category() {
    for entry in entries().filter(|entry| !SHOWN_AS_ALIASES.contains(&entry.mnemonic)) {
        let places: Vec<(usize, u8)> = every_choice().filter(|&(_, _, choice)| choice == Some(Choice::Insert(entry.mnemonic))).map(|(page, code, _)| (page, code)).collect();
        assert_eq!(places.len(), 1, "{} is at {places:?}", entry.mnemonic);
        let category = usize::from(places[0].1) / BUTTONS.len();
        assert!(CATEGORIES[category].entries.iter().any(|each| each.mnemonic == entry.mnemonic), "{} isn't in {}", entry.mnemonic, CATEGORIES[category].name);
    }
}

#[test]
fn right_right_and_left_left_turn_the_page_on_every_page_and_go_round() {
    for page in 0..pages() {
        assert_eq!(choose(page, NEXT_PAGE), Some(Choice::NextPage));
        assert_eq!(choose(page, PREVIOUS_PAGE), Some(Choice::PreviousPage));
        assert_eq!(turn(turn(page, Choice::NextPage), Choice::PreviousPage), page);
    }
    assert_eq!(turn(pages() - 1, Choice::NextPage), 0);
    assert_eq!(turn(0, Choice::PreviousPage), pages() - 1);
}

/// The categories whose first button turns a page hold one fewer, and the rest are full on
/// every page but their last.
#[test]
fn a_page_holds_eight_but_left_and_right_hold_seven() {
    let (left, right) = (6, 7);
    for (category, each) in CATEGORIES.iter().enumerate() {
        let most = if category == left || category == right { 7 } else { 8 };
        let offered = each.entries.iter().filter(|entry| !SHOWN_AS_ALIASES.contains(&entry.mnemonic)).count();
        let full_pages = offered / most;
        for page in 0..full_pages {
            assert_eq!(on_page(category, page).count(), most, "{} page {page}", each.name);
        }
    }
}

#[test]
fn only_codes_that_do_something_are_offered() {
    for page in 0..pages() {
        let Codes::Two(seconds) = codes(page) else { panic!("two buttons each") };
        for (first, bits) in seconds.into_iter().enumerate() {
            for second in 0..BUTTONS.len() {
                assert_eq!(bits & 1 << second != 0, choose(page, two(first, second)).is_some(), "page {page}: {first} {second}");
            }
        }
    }
}

/// Each inserts the instruction it names, an alias by its own name, so no page offers one
/// thing and writes another.
#[test]
fn every_instruction_in_it_inserts_as_itself() {
    let mut wrong = Vec::new();
    for (_, _, choice) in every_choice() {
        let Some(Choice::Insert(mnemonic)) = choice else { continue };
        let mut editor = Editor::new();
        editor.insert_instruction(mnemonic);
        let mut row = Text::<64>::new();
        write_word(editor.words()[0], &mut row).unwrap();
        let row = core::str::from_utf8(row.as_bytes()).unwrap();
        let written = mnemonic.split('.').next().unwrap();
        if row.split(' ').next().unwrap().split('.').next() != Some(written) {
            wrong.push(format!("{mnemonic} inserts {row}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The catalogue's own categories all fit on a page for now, so the layout's tried on longer
/// ones: Left and Right skip their page turners, and each page goes on where the last ended.
#[test]
fn a_long_category_goes_on_over_pages_round_its_page_turner() {
    let (arithmetic, left, right) = (0, 6, 7);
    let all = |category, count| -> Vec<Vec<(usize, usize)>> { (0..pages_needed(category, count)).map(|page| layout(category, page, count).collect()).collect() };
    assert_eq!(all(arithmetic, 10), [(0..8).map(|i| (i, i)).collect::<Vec<_>>(), vec![(0, 8), (1, 9)]]);
    assert_eq!(all(left, 9), [vec![(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5), (7, 6)], vec![(0, 7), (1, 8)]]);
    assert_eq!(all(right, 8), [(0..7).map(|i| (i, i)).collect::<Vec<_>>(), vec![(0, 7)]]);
    assert_eq!(pages_needed(arithmetic, 16), 2);
    assert_eq!(pages_needed(right, 14), 2);
    assert_eq!(pages_needed(right, 15), 3);
}

#[test]
fn turning_goes_round_however_many_pages_there_are() {
    assert_eq!(turn_of(0, Choice::NextPage, 3), 1);
    assert_eq!(turn_of(2, Choice::NextPage, 3), 0);
    assert_eq!(turn_of(0, Choice::PreviousPage, 3), 2);
    assert_eq!(turn_of(1, Choice::PreviousPage, 3), 0);
    assert_eq!(turn_of(1, Choice::Insert("add"), 3), 1);
}

fn inserted(mnemonic: &str) -> String {
    let mut editor = Editor::new();
    editor.insert_instruction(mnemonic);
    let mut row = Text::<64>::new();
    write_word(editor.words()[0], &mut row).unwrap();
    String::from_utf8(row.as_bytes().to_vec()).unwrap()
}

/// Those left out are left out because they'd read as something else, and they still have
/// pages.
#[test]
fn only_instructions_shown_as_their_aliases_are_left_out() {
    for mnemonic in SHOWN_AS_ALIASES {
        assert!(editor::reference::find(mnemonic).is_some(), "{mnemonic} has a page");
        assert!(every_choice().all(|(_, _, choice)| choice != Some(Choice::Insert(mnemonic))), "{mnemonic} isn't offered");
        let row = inserted(mnemonic);
        assert!(!row.starts_with(&format!("{mnemonic} ")), "{mnemonic} inserts {row}, so it could be offered");
    }
}

/// The bitfield inserts start on a field of their own, as all zeros would read as their
/// siblings.
#[test]
fn a_bitfield_insert_starts_with_a_field() {
    assert_eq!(inserted("ubfiz"), "ubfiz x0, x0, #4, #8");
    assert_eq!(inserted("bfi"), "bfi x0, x0, #4, #8");
    assert_eq!(inserted("csinc"), "csinc x0, x0, x1, eq");
    assert_eq!(inserted("extr"), "extr x0, x0, x1, #0");
}
