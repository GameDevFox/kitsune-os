//! The networks listed: names once, hidden ones left out, the saved one first.

use actions::codes::Codes;
use wifi::list::{code, List, MOST};

fn names(list: &List) -> Vec<(Vec<u8>, bool)> {
    list.names().map(|listed| (listed.name().to_vec(), listed.saved)).collect()
}

#[test]
fn each_name_once_without_hidden_ones() {
    let found: [&[u8]; 6] = [b"Den_5G", b"Den", b"", b"Den_5G", &[0; 9], b"Burrow"];
    let list = List::new(None, found.into_iter());
    assert_eq!(names(&list), [(b"Den_5G".to_vec(), false), (b"Den".to_vec(), false), (b"Burrow".to_vec(), false)]);
}

#[test]
fn the_saved_one_first_found_or_not() {
    let found: [&[u8]; 2] = [b"Den", b"Den_5G"];
    let list = List::new(Some(b"Den_5G"), found.into_iter());
    assert_eq!(names(&list), [(b"Den_5G".to_vec(), true), (b"Den".to_vec(), false)]);
    let list = List::new(Some(b"Away"), found.into_iter());
    assert_eq!(list.get(0).map(|listed| listed.name()), Some(&b"Away"[..]));
    assert_eq!(list.len(), 3);
}

#[test]
fn codes_are_two_buttons_one_for_each() {
    assert_eq!(List::new(None, [].into_iter()).codes(), Codes::None);
    let names: Vec<Vec<u8>> = (0..10).map(|n| format!("net{n}").into_bytes()).collect();
    let list = List::new(None, names.iter().map(|name| name.as_slice()));
    assert_eq!(list.codes(), Codes::Two([0xff, 0b11, 0, 0, 0, 0, 0, 0]));
    assert_eq!(code(9), [1, 1]);
    let many: Vec<Vec<u8>> = (0..40).map(|n| format!("net{n}").into_bytes()).collect();
    let list = List::new(Some(b"saved"), many.iter().map(|name| name.as_slice()));
    assert_eq!(list.len(), MOST, "as many as fit");
    assert_eq!(list.codes(), Codes::Two([0xff, 0xff, 0xff, 0, 0, 0, 0, 0]));
}
