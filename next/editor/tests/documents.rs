//! The word editor's documents, listed as programs are but for the examples.

use editor::examples::{code, Codes, Spot};
use editor::programs::{next_name, Column, Kind, List, ListOutcome};
use editor::Action;

fn documents(files: &[&str]) -> List {
    let mut list = List::of(Kind::Document);
    for file in files {
        list.add_file(file.as_bytes());
    }
    list
}

fn shown(list: &List) -> Vec<&[u8]> {
    list.names().iter().map(|name| name.shown()).collect()
}

#[test]
fn only_files_ending_in_txt_are_documents_and_show_without_it() {
    let list = documents(&["notes.txt", "program.prg", "words", "level-x.txt", "a.txt.bak", "document-2.txt"]);
    assert_eq!(shown(&list), [&b"document-2"[..], b"level-x", b"notes"], "a level's prefix means nothing here");
    assert_eq!(list.names()[2].file(), b"notes.txt");
    assert_eq!(list.names()[2].kind(), Kind::Document);
}

#[test]
fn a_new_documents_name_is_numbered_as_a_programs_is() {
    let list = documents(&["document-2.txt", "document-9.txt"]);
    let name = next_name(Kind::Document, list.names());
    assert_eq!(name.file(), b"document-10.txt");
    assert_eq!(next_name(Kind::Document, &[]).file(), b"document-1.txt");
    assert_eq!(documents(&["a.txt"]).act(Action::Confirm), ListOutcome::New);
}

#[test]
fn there_are_no_examples_beside_documents() {
    let mut list = documents(&["a.txt", "b.txt"]);
    assert_eq!(list.act(Action::Right), ListOutcome::Unchanged);
    assert_eq!(list.column(), Column::Programs);
    assert_eq!(list.act(Action::Trigger(code(Spot::Example(0)))), ListOutcome::Unchanged);
    let Codes::Two(seconds) = list.codes() else { panic!() };
    let pairs: u32 = seconds.iter().map(|second| second.count_ones()).sum();
    assert_eq!(pairs, 3, "New document and the two, and no examples");
}
