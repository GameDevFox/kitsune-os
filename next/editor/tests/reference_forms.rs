//! Every form's line on its page: a label and an example that fit their columns, and an
//! example that LLVM's assembler, `llvm-mc`, turns into a word that decodes as that very form,
//! so a slip such as `ldp`'s "before" example on its "after" form fails here.

use std::process::Command;

use aarch64::decode;
use editor::reference::page::{EXAMPLE_COLUMNS, LABEL_COLUMNS};
use editor::reference::{Entry, CATEGORIES};

fn swept() -> impl Iterator<Item = &'static Entry> {
    CATEGORIES.iter().flat_map(|category| category.entries)
}

/// What `llvm-mc` encodes each line as, in order.
fn llvm_words(lines: &[&str]) -> Vec<u32> {
    let input = lines.join("\n") + "\n";
    let output = Command::new("llvm-mc")
        .args(["-triple=aarch64", "-mattr=+all", "-show-encoding"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(input.as_bytes())?;
            child.wait_with_output()
        })
        .expect("llvm-mc, LLVM's assembler, must be installed");
    assert!(output.status.success(), "llvm-mc refused some of it:\n{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.split_once("encoding: [").map(|(_, bytes)| bytes.trim_end_matches(']').to_string()))
        .map(|bytes| {
            let bytes: Vec<u8> = bytes.split(',').map(|byte| u8::from_str_radix(byte.trim().trim_start_matches("0x"), 16).unwrap()).collect();
            u32::from_le_bytes(bytes.try_into().unwrap())
        })
        .collect()
}

#[test]
fn every_form_has_a_label_and_an_example_that_fit_their_columns() {
    for entry in swept() {
        for form in entry.forms {
            assert!(!form.label.is_empty() && !form.example.is_empty(), "{} has no label or example", form.name);
            // Each leaves a space before the next column.
            assert!(form.label.len() < LABEL_COLUMNS, "{}'s label is {} long", form.name, form.label.len());
            assert!(form.example.len() < EXAMPLE_COLUMNS, "{}'s example is {} long", form.name, form.example.len());
            // b.cond's are written with their condition, as b.eq.
            let written = form.example.split(' ').next().unwrap_or_default();
            let named = entry.mnemonic.strip_suffix("cond").map_or(written == entry.mnemonic, |start| written.starts_with(start));
            assert!(named, "{}'s example is written as another instruction", form.name);
            assert!(form.note.is_ascii() && !form.note.contains("  "), "{}'s note", form.name);
        }
    }
}

#[test]
fn every_example_assembles_to_its_own_form() {
    let forms: Vec<_> = swept().flat_map(|entry| entry.forms).collect();
    assert!(!forms.is_empty());
    let examples: Vec<_> = forms.iter().map(|form| form.example).collect();
    let words = llvm_words(&examples);
    assert_eq!(words.len(), forms.len(), "a word for each example");
    for (form, word) in forms.iter().zip(words) {
        let decoded = decode(word).map(|(decoded, _)| decoded.name);
        assert_eq!(decoded, Some(form.name), "`{}` is {decoded:?}, not {}", form.example, form.name);
    }
}
