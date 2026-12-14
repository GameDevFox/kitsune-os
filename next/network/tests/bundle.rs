use network::bundle::{find, MAGIC};

/// A bundle laid out as `network::bundle` describes, as `scripts/make-assets.py` builds it.
fn bundle(files: &[(&str, &[u8])]) -> Vec<u8> {
    let table: usize = files.iter().map(|(path, _)| 2 + path.len() + 8).sum();
    let mut out = MAGIC.to_vec();
    out.extend((files.len() as u32).to_le_bytes());
    let mut offset = out.len() + table;
    for (path, contents) in files {
        out.extend((path.len() as u16).to_le_bytes());
        out.extend(path.as_bytes());
        out.extend((offset as u32).to_le_bytes());
        out.extend((contents.len() as u32).to_le_bytes());
        offset += contents.len();
    }
    for (_, contents) in files {
        out.extend(*contents);
    }
    out
}

#[test]
fn each_file_is_found_by_its_path() {
    let packed = bundle(&[("/index.html", b"<p>hi</p>"), ("/style.css", b"p{}"), ("/empty.txt", b"")]);
    assert_eq!(find(&packed, "/index.html"), Some(&b"<p>hi</p>"[..]));
    assert_eq!(find(&packed, "/style.css"), Some(&b"p{}"[..]));
    assert_eq!(find(&packed, "/empty.txt"), Some(&b""[..]));
}

#[test]
fn a_path_not_in_it_is_not_found() {
    let packed = bundle(&[("/index.html", b"x")]);
    assert_eq!(find(&packed, "/index.htm"), None);
    assert_eq!(find(&packed, "/"), None);
}

#[test]
fn anything_but_a_bundle_finds_nothing() {
    assert_eq!(find(b"", "/index.html"), None);
    let mut other = bundle(&[("/index.html", b"x")]);
    other[..8].copy_from_slice(b"NOTFILES");
    assert_eq!(find(&other, "/index.html"), None);
}

#[test]
fn a_bundle_cut_short_finds_nothing_rather_than_reading_past_it() {
    let packed = bundle(&[("/a", b"first"), ("/b", b"second")]);
    for cut in 0..packed.len() {
        // Whatever's still whole may be found; nothing cut off may be.
        if let Some(found) = find(&packed[..cut], "/b") {
            assert_eq!(found, b"second");
        }
    }
}
