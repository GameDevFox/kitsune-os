//! Every form, with operands at their edges, checked against LLVM's assembler, `llvm-mc`:
//! the text this writes must assemble to the word this encodes, and the word must decode
//! back to the same form and values.

use std::process::Command;

use aarch64::{address_unit, alias, decode, encode, write, write_preferred, Error, Form, Operand, Rule, ALIASES, FORMS, MAX_OPERANDS, PSTATE_FIELDS};

/// `PMCCNTR_EL0`, the cycle counter: op0 3, op1 3, CRn 9, CRm 13, op2 0.
const PMCCNTR_EL0: i64 = 3 << 14 | 3 << 11 | 9 << 7 | 13 << 3;
/// The lowest and highest system registers that can be named: op0 2 and 3.
const LOWEST_SYSTEM_REGISTER: i64 = 2 << 14;
const HIGHEST_SYSTEM_REGISTER: i64 = (1 << 16) - 1;

/// Values worth trying for an operand: its edges, and one between.
fn samples(operand: &Operand) -> Vec<i64> {
    match *operand {
        Operand::Register { .. } => vec![0, 1, 17, 30, 31],
        Operand::Unsigned { scale, most, .. } => vec![0, 1 << scale, i64::from(most) << scale, i64::from(most / 2) << scale],
        Operand::Steps { field, step } => vec![0, ((1 << field.width) - 1) * i64::from(step)],
        Operand::Signed { field, scale } => {
            let half = 1i64 << (field.width - 1);
            vec![0, 1 << scale, -(1 << scale), (half - 1) << scale, -half << scale]
        }
        Operand::Address { low, high, page } => {
            let half = 1i64 << (low.width + high.width - 1);
            let unit = address_unit(page);
            vec![0, unit, -unit, 3 * unit, (half - 1) * unit, -half * unit]
        }
        Operand::Offset { field } => {
            let half = 1i64 << (field.width - 1);
            vec![0, 4, -4, (half - 1) * 4, -half * 4]
        }
        Operand::ShiftType { rotate, .. } => if rotate { vec![0, 1, 2, 3] } else { vec![0, 1, 2] },
        Operand::Condition { .. } => vec![0, 1, 10, 14, 15],
        Operand::SystemRegister(_) => vec![PMCCNTR_EL0, LOWEST_SYSTEM_REGISTER, HIGHEST_SYSTEM_REGISTER],
        Operand::Barrier { .. } => vec![1, 3, 5, 8, 11, 15],
        Operand::Pstate(_) => PSTATE_FIELDS.iter().map(|&(value, _)| value).collect(),
        // Elements of 64, 32, 16, 8, 4 and 2 bits, rotated and not.
        Operand::Bitmask { wide: true, .. } => [0xff, 0x5555_5555_5555_5555, 0xffff_0000_ffff_0000, 0x8000_0000_0000_0001, 0x7fff_ffff_ffff_fffe, 0x0f0f_0f0f_0f0f_0f0f_u64].map(|bits| bits as i64).to_vec(),
        Operand::Bitmask { wide: false, .. } => vec![0xff, 0x5555_5555, 0x8000_0001, 0xffff_fffe, 0x3c3c_3c3c, 0x0ff0_0ff0],
        Operand::TestBit { .. } => vec![0, 5, 31, 32, 63],
    }
}

/// Rows of values for a form, each operand going through its samples in turn, each one a
/// step further along than the operand before, so no row gives two registers the same
/// number: LLVM refuses a load into its own base with writeback, or a pair of one register.
fn rows(form: &Form) -> Vec<Vec<i64>> {
    let samples: Vec<Vec<i64>> = form.operands.iter().map(samples).collect();
    let count = samples.iter().map(Vec::len).max().unwrap_or(1);
    (0..count).map(|row| samples.iter().enumerate().map(|(index, values)| values[(row + index) % values.len()]).collect()).collect()
}

fn text(form: &Form, values: &[i64]) -> String {
    let mut out = String::new();
    write(form, values, &mut out).unwrap();
    out
}

/// What `llvm-mc` encodes each line as, in order.
fn llvm_words(lines: &[String]) -> Vec<u32> {
    let input = lines.join("\n") + "\n";
    let output = Command::new("llvm-mc")
        // Every extension, as some system registers and PSTATE fields belong to later ones.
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
fn every_form_encodes_as_llvm_does_and_decodes_back() {
    let cases: Vec<(&Form, Vec<i64>)> = FORMS.iter().flat_map(|form| rows(form).into_iter().map(move |values| (form, values))).collect();
    let lines: Vec<String> = cases.iter().map(|(form, values)| text(form, values)).collect();
    let words = llvm_words(&lines);
    assert_eq!(words.len(), cases.len(), "llvm-mc gave a word for every line");
    for ((form, values), (line, &expected)) in cases.iter().zip(lines.iter().zip(&words)) {
        let word = encode(form, values).unwrap_or_else(|error| panic!("{line}: {error:?}"));
        assert_eq!(word, expected, "{line}: {word:#010x}, but llvm-mc gives {expected:#010x}");
        let (decoded, decoded_values) = decode(word).unwrap_or_else(|| panic!("{line}: {word:#010x} doesn't decode"));
        assert_eq!(decoded.name, form.name, "{line}");
        let mut padded = [0; MAX_OPERANDS];
        padded[..values.len()].copy_from_slice(values);
        assert_eq!(decoded_values, padded, "{line}");
    }
}

#[test]
fn every_alias_assembles_as_its_real_form_and_is_read_back_as_itself() {
    let mut cases = Vec::new();
    for each in ALIASES {
        let form = FORMS.iter().find(|form| form.name == each.form).unwrap();
        for mut values in rows(form) {
            each.fixed.iter().for_each(|&(index, value)| values[index] = value);
            each.rules.iter().for_each(|&rule| satisfy(rule, &mut values));
            // Satisfying a rule can push a value past what its operand holds.
            if encode(form, &values).is_err() {
                continue;
            }
            // A row may happen to match an alias earlier in the list; only this one's are its.
            if alias(form, &values).map(|found| found.mnemonic) == Some(each.mnemonic) {
                cases.push((form, values));
            }
        }
    }
    let lines: Vec<String> = cases
        .iter()
        .map(|(form, values)| {
            let mut out = String::new();
            write_preferred(form, values, &mut out).unwrap();
            out
        })
        .collect();
    assert!(ALIASES.iter().all(|each| lines.iter().any(|line| line.starts_with(each.mnemonic))), "every alias is tried");
    let words = llvm_words(&lines);
    assert_eq!(words.len(), cases.len());
    for ((form, values), (line, &expected)) in cases.iter().zip(lines.iter().zip(&words)) {
        assert_eq!(encode(form, values).unwrap(), expected, "{line}");
        let (decoded, decoded_values) = decode(expected).unwrap();
        let mut out = String::new();
        write_preferred(decoded, &decoded_values[..decoded.operands.len()], &mut out).unwrap();
        assert_eq!(&out, line);
    }
}

/// Changes `values` so `rule` holds, where it can.
fn satisfy(rule: Rule, values: &mut [i64]) {
    match rule {
        Rule::Same(first, second) => values[second] = values[first],
        Rule::Below(index, number) => values[index] %= number,
        Rule::Before(first, second) if values[first] > values[second] => values.swap(first, second),
        Rule::Before(..) => {}
        Rule::Next(first, second) => values[second] = values[first] + 1,
    }
}

#[test]
fn no_word_could_be_two_forms() {
    for (index, first) in FORMS.iter().enumerate() {
        for second in &FORMS[index + 1..] {
            let disagree = (first.bits ^ second.bits) & first.mask & second.mask;
            assert_ne!(disagree, 0, "{} and {} could both match a word", first.name, second.name);
        }
    }
}

#[test]
fn a_form_names_only_its_own_bits() {
    for form in FORMS {
        assert_eq!(form.bits & !form.mask, 0, "{}", form.name);
    }
}

fn form(name: &str) -> &'static Form {
    FORMS.iter().find(|form| form.name == name).unwrap()
}

#[test]
fn values_an_operand_cant_hold_are_refused() {
    let add = form("ADD_64_addsub_imm");
    assert_eq!(encode(add, &[0, 1, 2]), Err(Error::WrongCount));
    assert_eq!(encode(add, &[0, 1, 2, 0, 0]), Err(Error::WrongCount));
    assert_eq!(encode(add, &[32, 1, 2, 0]), Err(Error::Unencodable { operand: 0 }));
    assert_eq!(encode(add, &[-1, 1, 2, 0]), Err(Error::Unencodable { operand: 0 }));
    assert_eq!(encode(add, &[0, 1, 4096, 0]), Err(Error::Unencodable { operand: 2 }));
    assert_eq!(encode(add, &[0, 1, 2, 6]), Err(Error::Unencodable { operand: 3 }));
    let load = form("LDR_64_ldst_pos");
    assert_eq!(encode(load, &[0, 1, 4]), Err(Error::Unencodable { operand: 2 }));
    assert_eq!(encode(load, &[0, 1, 4096 * 8]), Err(Error::Unencodable { operand: 2 }));
    let branch = form("B_only_branch_imm");
    assert_eq!(encode(branch, &[2]), Err(Error::Unencodable { operand: 0 }));
    assert_eq!(encode(branch, &[1 << 27]), Err(Error::Unencodable { operand: 0 }));
    assert_eq!(encode(branch, &[-(1 << 27) - 4]), Err(Error::Unencodable { operand: 0 }));
    let orr = form("ORR_32_log_shift");
    assert_eq!(encode(orr, &[0, 1, 2, 0, 32]), Err(Error::Unencodable { operand: 4 }));
    let mrs = form("MRS_RS_systemmove");
    assert_eq!(encode(mrs, &[0, 1 << 14]), Err(Error::Unencodable { operand: 1 }));
    assert_eq!(encode(mrs, &[0, 1 << 16]), Err(Error::Unencodable { operand: 1 }));
}

#[test]
fn a_word_of_no_known_form_doesnt_decode() {
    // `udf #0`, the permanently undefined instruction.
    assert!(decode(0).is_none());
}

#[test]
fn instructions_are_written_as_people_write_them() {
    let cases: [(&str, &[i64], &str); 10] = [
        ("ADD_64_addsub_imm", &[0, 1, 4, 0], "add x0, x1, #4"),
        ("ADD_64_addsub_imm", &[31, 31, 1, 12], "add sp, sp, #1, lsl #12"),
        ("SUBS_32S_addsub_imm", &[31, 2, 3, 0], "subs wzr, w2, #3"),
        ("MOVZ_64_movewide", &[3, 0x1234, 32], "movz x3, #4660, lsl #32"),
        ("LDR_64_ldst_pos", &[0, 31, 16], "ldr x0, [sp, #16]"),
        ("B_only_condbranch", &[1, -12], "b.ne #-0xc"),
        ("B_only_branch_imm", &[0x24], "b #0x24"),
        ("B_only_branch_imm", &[0], "b #0x0"),
        ("MRS_RS_systemmove", &[2, PMCCNTR_EL0], "mrs x2, PMCCNTR_EL0"),
        ("NOP_HI_hints", &[], "nop"),
    ];
    for (name, values, expected) in cases {
        assert_eq!(text(form(name), values), expected);
    }
}

/// What a number entered in decimal greys, for every operand but those whose numbers aren't
/// all between: its ends are held and a step in, a step past either isn't, and nor is half a
/// step in.
#[test]
fn each_operand_holds_the_ends_of_its_range_and_its_steps_only() {
    for form in FORMS {
        let (_, start) = decode(encode(form, &rows(form)[0]).unwrap()).unwrap();
        for (index, operand) in form.operands.iter().enumerate() {
            if matches!(operand, Operand::Bitmask { .. } | Operand::Pstate(_) | Operand::SystemRegister(_)) {
                continue;
            }
            let holds = |value: i64| {
                let mut values = start;
                values[index] = value;
                encode(form, &values[..form.operands.len()]).is_ok()
            };
            let range = operand.range();
            let name = form.name;
            assert!(holds(range.lowest) && holds(range.highest), "{name} {operand:?} {range:?}");
            assert!(!holds(range.lowest - range.step) && !holds(range.highest + range.step), "{name} {operand:?} {range:?}");
            assert!(holds(range.lowest + range.step), "{name} {operand:?} {range:?}");
            assert!(range.step == 1 || !holds(range.lowest + range.step / 2), "{name} {operand:?} {range:?}");
        }
    }
}

#[test]
fn each_operand_holds_its_largest_number_and_no_larger() {
    /// More than any operand's smallest step.
    const BEYOND: i64 = 64;
    for form in FORMS {
        // From a word of the form: its fixed bits with its first samples, as its bits alone
        // may hold a reserved value, as a PSTATE field none names.
        let (_, start) = decode(encode(form, &rows(form)[0]).unwrap()).unwrap();
        for (index, operand) in form.operands.iter().enumerate() {
            // Not every number up to its largest is one: see `a_logical_number_is_...`.
            if matches!(operand, Operand::Bitmask { .. }) {
                continue;
            }
            let holds = |value: i64| {
                let mut values = start;
                values[index] = value;
                encode(form, &values[..form.operands.len()]).is_ok()
            };
            let largest = i64::try_from(operand.largest()).unwrap();
            let sign = if operand.signed() { -1 } else { 1 };
            assert!(holds(sign * largest), "{} {operand:?}", form.name);
            // Twice as far too, for an operand whose steps are wider than `BEYOND`, as `adrp`'s pages.
            assert!(!(largest + 1..=largest + BEYOND).chain([2 * largest]).any(|size| holds(sign * size)), "{} {operand:?}", form.name);
            // A signed one holds `-largest`, above.
            assert!(operand.signed() || !(-BEYOND..0).any(holds), "{} {operand:?}", form.name);
        }
    }
}
