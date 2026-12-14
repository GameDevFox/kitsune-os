use aarch64::{ALIASES, FORMS};
use editor::reference::{entries, find, for_form, CATEGORIES, SHORT_MOST};

/// A form with an entry is offered for writing; one without is only read, as in the memory
/// viewer: "One list of forms" in `docs/vision.md`.
#[test]
fn a_form_is_in_one_entry_or_none() {
    for form in FORMS {
        let count = entries().filter(|entry| !entry.alias && entry.has_form(form.name)).count();
        assert!(count <= 1, "{} is in {count} entries", form.name);
    }
    assert!(FORMS.iter().any(|form| for_form(form.name).is_none()), "some are only read");
}

#[test]
fn every_form_an_entry_names_exists_and_shares_its_mnemonic() {
    for entry in entries().filter(|entry| !entry.alias) {
        assert!(!entry.forms.is_empty(), "{} has no forms", entry.mnemonic);
        for name in entry.forms.iter().map(|form| form.name) {
            let form = FORMS.iter().find(|form| form.name == name).unwrap_or_else(|| panic!("{name} isn't a form"));
            // A conditional branch's mnemonic is "b", written with its condition after a dot.
            assert!(entry.mnemonic.split('.').next() == Some(form.mnemonic), "{name} is {}, not {}", form.mnemonic, entry.mnemonic);
        }
    }
}

/// An alias's entry names the real forms it can be inserted as, each one Arm writes that way.
#[test]
fn an_alias_entry_names_forms_it_is_an_alias_of() {
    for entry in entries().filter(|entry| entry.alias) {
        assert!(!entry.forms.is_empty(), "{} has no forms", entry.mnemonic);
        for name in entry.forms.iter().map(|form| form.name) {
            assert!(ALIASES.iter().any(|alias| alias.mnemonic == entry.mnemonic && alias.form == name), "{} isn't an alias of {name}", entry.mnemonic);
        }
    }
    assert_eq!(for_form("SUBS_64_addsub_shift").map(|entry| entry.mnemonic), Some("subs"), "an alias, cmp, doesn't claim its real form");
}

#[test]
fn each_category_has_entries_and_finds_its_own() {
    for category in &CATEGORIES {
        assert!(!category.entries.is_empty(), "{} is empty", category.name);
        for entry in category.entries {
            assert_eq!(find(entry.mnemonic).map(|found| found.short), Some(entry.short), "{}", entry.mnemonic);
        }
    }
}

#[test]
fn mnemonics_are_unique_and_descriptions_fit() {
    let all: Vec<_> = entries().collect();
    for (index, entry) in all.iter().enumerate() {
        assert!(all[..index].iter().all(|earlier| earlier.mnemonic != entry.mnemonic), "{} twice", entry.mnemonic);
        assert!(entry.short.len() <= SHORT_MOST, "{}'s short description is {} long", entry.mnemonic, entry.short.len());
        assert!(entry.long.is_ascii() && entry.short.is_ascii(), "{} has text the font can't draw", entry.mnemonic);
        assert!(!entry.long.contains("  "), "{} has a double space, from a line continuation", entry.mnemonic);
    }
}

#[test]
fn a_form_finds_its_entry() {
    assert_eq!(for_form("ADD_32_addsub_imm").unwrap().mnemonic, "add");
    assert_eq!(for_form("B_only_condbranch").unwrap().mnemonic, "b.cond");
    assert!(for_form("NOT_A_FORM").is_none());
}
