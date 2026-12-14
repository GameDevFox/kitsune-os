//! An instruction's forms, which its reference entry lists, and switching between them while
//! it's edited, keeping what operands carry over: the user's design, 2026-12-11. Each step
//! should change one thing, so `add`'s go x number, x register, w register, w number.

use core::mem::discriminant;

use aarch64::{decode, encode, Form, FORMS, MAX_OPERANDS};

use crate::reference::{self, FormText};
use crate::starting_word;

/// The forms of `form`'s entry, if it has more than one.
fn siblings(form: &Form) -> Option<&'static [FormText]> {
    reference::for_form(form.name).map(|entry| entry.forms).filter(|forms| forms.len() > 1)
}

/// Which of its entry's forms `form` is, from 0, and how many there are, if more than one.
pub fn place(form: &Form) -> Option<(usize, usize)> {
    let forms = siblings(form)?;
    Some((forms.iter().position(|each| each.name == form.name)?, forms.len()))
}

/// The word `form` with `values` becomes as the form `step` along from it, wrapping around:
/// each operand of the same kind in the same place keeps its value, if the new form can hold
/// it, and the rest start as an inserted one's do.
pub fn switched(form: &Form, values: &[i64; MAX_OPERANDS], step: isize) -> Option<u32> {
    let forms = siblings(form)?;
    let (place, count) = place(form)?;
    let name = forms[(place as isize + step).rem_euclid(count as isize) as usize].name;
    let new = FORMS.iter().find(|each| each.name == name)?;
    let start = starting_word(new);
    let (_, mut kept) = decode(start).filter(|(decoded, _)| decoded.name == new.name)?;
    let operands = new.operands.len();
    for (index, (old, now)) in form.operands.iter().zip(new.operands).enumerate() {
        if discriminant(old) != discriminant(now) {
            continue;
        }
        let before = kept[index];
        kept[index] = values[index];
        if encode(new, &kept[..operands]).is_err() {
            kept[index] = before;
        }
    }
    Some(encode(new, &kept[..operands]).unwrap_or(start))
}
