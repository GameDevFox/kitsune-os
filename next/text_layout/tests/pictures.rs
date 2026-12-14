use text_layout::pictures::{columns, pieces, unknown_codes, Picture, Piece};

/// The text `pieces` gives back, with each picture as `#`.
fn flat(text: &[u8]) -> Vec<u8> {
    pieces(text).flat_map(|piece| match piece {
        Piece::Text(text) => text.to_vec(),
        Piece::Picture(_) => b"#".to_vec(),
    }).collect()
}

#[test]
fn a_code_is_a_picture_and_the_rest_is_text() {
    let found: Vec<Piece> = pieces(b"{B} back   hold {LT} to pick").collect();
    assert_eq!(found, [Piece::Picture(Picture::B), Piece::Text(b" back   hold "), Piece::Picture(Picture::LeftTrigger), Piece::Text(b" to pick")]);
    assert_eq!(pieces(b"{RS}{Menu}").collect::<Vec<_>>(), [Piece::Picture(Picture::RightStick), Piece::Picture(Picture::Menu)]);
}

#[test]
fn plain_text_is_one_piece() {
    assert_eq!(pieces(b"Up/Down move").collect::<Vec<_>>(), [Piece::Text(b"Up/Down move")]);
    assert_eq!(pieces(b"").count(), 0);
}

#[test]
fn a_doubled_brace_is_a_brace() {
    assert_eq!(flat(b"{{B}} is {B}"), b"{B} is #");
}

/// So a mistake shows on the screen.
#[test]
fn a_code_with_no_picture_is_drawn_as_written() {
    assert_eq!(flat(b"{Bee} back {A"), b"{Bee} back {A");
    assert_eq!(flat(b"a } b"), b"a } b");
    assert_eq!(unknown_codes(b"{Bee} {B} {{x}} {RT} {lt}").collect::<Vec<_>>(), [b"Bee".as_slice(), b"lt"]);
}

#[test]
fn a_picture_takes_two_columns() {
    assert_eq!(columns(b"{B} back"), 2 + 5);
    assert_eq!(columns(b"{{"), 1);
    assert_eq!(columns(b"{Bee}"), 5);
}

/// Every code in the kernel's byte strings names a picture, so none is drawn as written by
/// mistake. Rust's own format strings are `str`s, not byte strings, so they aren't read.
#[test]
fn every_code_in_the_kernel_names_a_picture() {
    let mut files = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../kernel/src"))];
    let mut checked = 0;
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(std::fs::read_dir(&path).unwrap().map(|entry| entry.unwrap().path()));
            continue;
        }
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        // A `b"` that ends a word, as in `"dsb sy"`, isn't a byte string's start.
        let starts = source.match_indices("b\"").filter(|&(at, _)| at == 0 || !source.as_bytes()[at - 1].is_ascii_alphanumeric() && source.as_bytes()[at - 1] != b'_');
        for literal in starts.filter_map(|(at, _)| source[at + 2..].split('"').next()) {
            checked += usize::from(literal.contains('{'));
            let unknown: Vec<&[u8]> = unknown_codes(literal.as_bytes()).collect();
            assert!(unknown.is_empty(), "{}: {literal:?} has codes with no picture: {unknown:?}", path.display());
        }
    }
    assert!(checked > 30, "only {checked} byte strings with codes found");
}
