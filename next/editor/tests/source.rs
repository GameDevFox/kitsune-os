use editor::examples::EXAMPLES;
use editor::programs::Name;
use editor::source::Source;

fn name(shown: &str) -> Name {
    Name::from_file(format!("{shown}.prg").as_bytes()).unwrap()
}

#[test]
fn a_file_saves_to_itself_only_when_changed() {
    let source = Source::file(name("mine"));
    assert_eq!(source.to_save(&[1, 2], false, &[]), None);
    assert_eq!(source.to_save(&[1, 2], true, &[]), Some(name("mine")));
    assert_eq!(source.shown(), b"mine");
    assert!(!source.is_example());
}

#[test]
fn an_example_left_as_it_is_saves_nothing_however_it_was_flagged() {
    let source = Source::example(0);
    assert_eq!(source.to_save(EXAMPLES[0].words, true, &[]), None);
    assert_eq!(source.to_save(EXAMPLES[0].words, false, &[]), None);
    assert_eq!(source.shown(), b"add");
    assert!(source.is_example());
    assert_eq!(source.name(), None);
}

#[test]
fn a_changed_example_saves_a_copy_then_goes_on_saving_to_it() {
    let mut source = Source::example(0);
    let changed = [EXAMPLES[0].words[0]];
    assert_eq!(source.to_save(&changed, false, &[name("add")]), Some(name("add-2")));
    source.saved_as(name("add-2"));
    assert!(!source.is_example());
    assert_eq!(source.shown(), b"add-2");
    assert_eq!(source.to_save(&changed, false, &[]), None);
    assert_eq!(source.to_save(&changed, true, &[]), Some(name("add-2")));
    // Changed back, the copy still saves: it's a file of its own now.
    assert_eq!(source.to_save(EXAMPLES[0].words, true, &[]), Some(name("add-2")));
    assert_eq!(source.example_index(), Some(0));
}

#[test]
fn back_at_the_list_it_is_only_its_file() {
    let mut source = Source::example(3);
    source.saved_as(name("memory"));
    source.leave_example();
    assert_eq!((source.example_index(), source.name()), (None, Some(name("memory"))));
    let mut untouched = Source::example(3);
    untouched.leave_example();
    assert_eq!(untouched.to_save(&[1], true, &[]), None);
}

#[test]
fn there_is_no_example_past_the_last() {
    assert_eq!(Source::example(EXAMPLES.len()).example_index(), None);
}
