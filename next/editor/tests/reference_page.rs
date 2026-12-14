//! Laying out an instruction's page: "A page is what all its forms share, then each form" in
//! `docs/vision.md`.

use editor::reference::page::{layout, pages, Placed, Row, ROWS};
use editor::reference::{form, Entry, FormText};

const FORMS: &[FormText] = &[
    form("A", "x, number", "add x0, x1, #4", "first"),
    form("B", "x, register", "add x0, x1, x2", "a note long enough to wrap onto a second line under itself, as notes of forms can be when there's more to say"),
    form("C", "w, register", "add w0, w1, w2", ""),
];

static SHORT: Entry = Entry { mnemonic: "short", forms: FORMS, alias: false, short: "", long: "One.\n\nTwo." };

/// A summary of 25 lines, with its gaps, so the heading and first form don't fit after it.
static LONG: Entry = Entry {
    mnemonic: "long",
    forms: FORMS,
    alias: false,
    short: "",
    long: "1\n\n2\n\n3\n\n4\n\n5\n\n6\n\n7\n\n8\n\n9\n\n10\n\n11\n\n12\n\n13",
};

/// A summary of 19 lines, with its gaps: the forms fit after it only without blank lines.
static TIGHT: Entry = Entry {
    mnemonic: "tight",
    forms: FORMS,
    alias: false,
    short: "",
    long: "1\n\n2\n\n3\n\n4\n\n5\n\n6\n\n7\n\n8\n\n9\n\n10",
};

/// A summary of 24 lines, with its gaps: the heading would fit on the last line, alone.
static ORPHAN: Entry = Entry {
    mnemonic: "orphan",
    forms: FORMS,
    alias: false,
    short: "",
    long: "1\n\n2\n\n3\n\n4\n\n5\n\n6\n\n7\n\n8\n\n9\n\n10\n\n11\n\n12\n12",
};

fn placed(entry: &'static Entry) -> Vec<Placed> {
    layout(entry).collect()
}

#[test]
fn a_short_page_is_its_paragraphs_with_a_gap_then_the_forms_in_order_spaced_out() {
    let rows = placed(&SHORT);
    let lines: Vec<_> = rows.iter().map(|placed| (placed.page, placed.line)).collect();
    assert_eq!(lines, [(0, 0), (0, 2), (0, 4), (0, 5), (0, 7), (0, 8), (0, 9), (0, 11)]);
    assert_eq!(rows[0].row, Row::Text(b"One."));
    assert_eq!(rows[2].row, Row::Heading);
    assert_eq!(rows[3].row, Row::Form { label: "x, number", example: "add x0, x1, #4", note: b"first" });
    assert!(matches!(rows[5].row, Row::Note(_)), "the long note wraps under itself");
    assert!(matches!(rows[6].row, Row::Note(_)));
    assert_eq!(rows[7].row, Row::Form { label: "w, register", example: "add w0, w1, w2", note: b"" });
    assert_eq!(pages(&SHORT), 1);
}

#[test]
fn what_runs_over_goes_on_another_page_and_the_heading_keeps_its_first_form() {
    let rows = placed(&LONG);
    assert_eq!(pages(&LONG), 2);
    let heading = rows.iter().find(|placed| placed.row == Row::Heading).unwrap();
    let first = rows.iter().find(|placed| matches!(placed.row, Row::Form { .. })).unwrap();
    assert_eq!((heading.page, heading.line), (1, 0), "a new page starts with no gap");
    assert_eq!(first.page, heading.page);
    assert!(rows.iter().all(|placed| placed.line < ROWS));
}

/// A paragraph that would end a page part-way goes whole onto the next.
#[test]
fn a_block_that_does_not_fit_starts_the_next_page_rather_than_splitting() {
    for entry in [&SHORT, &LONG] {
        let rows = placed(entry);
        for pair in rows.windows(2) {
            if let Row::Note(_) = pair[1].row {
                assert_eq!(pair[0].page, pair[1].page, "a form's note stays with it");
            }
        }
    }
    let twelfth = placed(&LONG).into_iter().find(|placed| placed.row == Row::Text(b"12")).unwrap();
    assert_eq!((twelfth.page, twelfth.line), (0, 22));
}

#[test]
fn every_entry_lays_out_every_form_once() {
    for entry in editor::reference::entries() {
        let forms = layout(entry).filter(|placed| matches!(placed.row, Row::Form { .. })).count();
        assert_eq!(forms, entry.forms.len(), "{}", entry.mnemonic);
    }
}

#[test]
fn the_heading_never_ends_a_page_without_its_first_form() {
    let rows = placed(&ORPHAN);
    let heading = rows.iter().find(|placed| placed.row == Row::Heading).unwrap();
    assert_eq!((heading.page, heading.line), (1, 0));
}

#[test]
fn forms_go_without_blank_lines_rather_than_take_another_page() {
    let rows = placed(&TIGHT);
    assert_eq!(pages(&TIGHT), 1);
    let forms: Vec<_> = rows.iter().filter(|placed| matches!(placed.row, Row::Form { .. })).map(|placed| placed.line).collect();
    assert_eq!(forms, [21, 22, 25], "packed, the second's note wrapping onto 23 and 24");
}
