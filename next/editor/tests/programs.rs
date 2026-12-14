use editor::programs::{next_name, Kind, List, ListOutcome, Name, MAX_PROGRAMS};
use editor::Action;

fn name(file: &str) -> Name {
    Name::from_file(file.as_bytes()).unwrap()
}

fn list(files: &[&str]) -> List {
    let mut list = List::new();
    for file in files {
        list.add_file(file.as_bytes());
    }
    list
}

fn shown(list: &List) -> Vec<String> {
    list.names().iter().map(|name| String::from_utf8(name.shown().to_vec()).unwrap()).collect()
}

#[test]
fn only_files_ending_in_prg_are_programs_and_show_without_it() {
    assert_eq!(name("program-1.prg").shown(), b"program-1");
    assert_eq!(name("program-1.prg").file(), b"program-1.prg");
    for not_one in ["program", "images", ".prg", "a.prg.bak", ""] {
        assert!(Name::from_file(not_one.as_bytes()).is_none(), "{not_one}");
    }
    // TaigaFS names are 24 bytes at most, ending included.
    assert!(Name::from_file(b"twenty-four-bytes-xx.prg").is_some());
    assert!(Name::from_file(b"twenty-five-bytes-xxx.prg").is_none());
}

#[test]
fn the_list_keeps_programs_in_natural_order() {
    let list = list(&["program-10.prg", "images", "program-9.prg", "program.prg", "alpha.prg", "program-2.prg"]);
    assert_eq!(shown(&list), ["alpha", "program", "program-2", "program-9", "program-10"]);
}

#[test]
fn a_new_name_is_one_past_the_highest_numbered() {
    assert_eq!(next_name(Kind::Program, &[]).shown(), b"program-1");
    assert_eq!(next_name(Kind::Program, &[name("program.prg"), name("other.prg")]).shown(), b"program-1");
    assert_eq!(next_name(Kind::Program, &[name("program-2.prg"), name("program-10.prg"), name("program-x.prg")]).shown(), b"program-11");
}

#[test]
fn new_program_comes_first_and_opens_what_is_selected() {
    let mut list = list(&["b.prg", "a.prg"]);
    assert_eq!(list.selected(), 0);
    assert_eq!(list.act(Action::Confirm), ListOutcome::New);
    assert_eq!(list.act(Action::Up), ListOutcome::Unchanged);
    assert_eq!(list.act(Action::Down), ListOutcome::Changed);
    assert_eq!(list.act(Action::Confirm), ListOutcome::Open(name("a.prg")));
    list.act(Action::Down);
    assert_eq!(list.act(Action::Down), ListOutcome::Unchanged);
    assert_eq!(list.selected(), 2);
    list.act(Action::Home);
    assert_eq!(list.selected(), 0);
    list.act(Action::End);
    assert_eq!(list.selected(), 2);
    assert_eq!(list.act(Action::Back), ListOutcome::Back);
}

#[test]
fn deleting_asks_first_and_anything_but_confirm_keeps_it() {
    let mut list = list(&["a.prg", "b.prg"]);
    // Nothing to delete on New program.
    assert_eq!(list.act(Action::Delete), ListOutcome::Unchanged);
    assert_eq!(list.asking(), None);
    list.act(Action::Down);
    assert_eq!(list.act(Action::Delete), ListOutcome::Changed);
    assert_eq!(list.asking(), Some(name("a.prg")));
    // A second Delete, as a double tap of X, doesn't delete.
    assert_eq!(list.act(Action::Delete), ListOutcome::Changed);
    assert_eq!(list.asking(), None);
    for keeps in [Action::Back, Action::Down, Action::Char(b'y')] {
        list.act(Action::Delete);
        assert_eq!(list.act(keeps), ListOutcome::Changed);
        assert_eq!(list.asking(), None);
        assert_eq!(list.selected(), 1, "{keeps:?} moved the selection");
    }
    list.act(Action::Delete);
    assert_eq!(list.act(Action::Confirm), ListOutcome::Delete(name("a.prg")));
    assert_eq!(list.asking(), None);
}

#[test]
fn removing_the_last_program_keeps_a_row_selected() {
    let mut list = list(&["a.prg", "b.prg"]);
    list.act(Action::End);
    list.remove(name("b.prg"));
    assert_eq!(shown(&list), ["a"]);
    assert_eq!(list.selected(), 1);
    list.remove(name("a.prg"));
    assert_eq!(list.selected(), 0);
    assert!(list.names().is_empty());
}

#[test]
fn selecting_by_name_finds_its_row() {
    let mut list = list(&["a.prg", "b.prg", "c.prg"]);
    list.select(name("c.prg"));
    assert_eq!(list.selected(), 3);
    list.select(name("gone.prg"));
    assert_eq!(list.selected(), 3);
}

#[test]
fn a_full_list_makes_no_new_program() {
    let mut list = List::new();
    for number in 1..=MAX_PROGRAMS + 3 {
        list.add_file(format!("program-{number}.prg").as_bytes());
    }
    assert_eq!(list.names().len(), MAX_PROGRAMS);
    assert!(list.full());
    assert_eq!(list.act(Action::Confirm), ListOutcome::Unchanged);
}

#[test]
fn a_levels_program_has_its_own_file_and_is_left_off_the_list() {
    let name = Name::level("add").unwrap();
    assert_eq!(name.file(), b"level-add.prg");
    let mut list = List::new();
    list.add_file(name.file());
    list.add_file(b"mine.prg");
    assert_eq!(list.names().iter().map(|name| name.shown()).collect::<Vec<_>>(), [b"mine".as_slice()]);
    assert_eq!(Name::level("a-name-far-too-long-for-a-file"), None);
}
