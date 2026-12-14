//! The recognized tier, checked against LLVM's disassembler, `llvm-mc`, limited to what the
//! Pi 4's processor has.

use std::process::{Command, Stdio};

use aarch64::recognize;

/// The Pi 4's features, as LLVM names them: `make-recognized.py`'s `FEATURES`.
const PI_FEATURES: &str = "-mattr=+v8a,+fp-armv8,+neon,+crc";

/// What `llvm-mc` makes of each word: its text, or `None` where it isn't an instruction.
fn llvm_disassembles(words: &[u32]) -> Vec<Option<String>> {
    let input: String = words.iter().map(|word| word.to_le_bytes().iter().map(|byte| format!("{byte:#04x} ")).collect::<String>() + "\n").collect();
    let output = Command::new("llvm-mc")
        .args(["-triple=aarch64", PI_FEATURES, "-disassemble"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(input.as_bytes())?;
            child.wait_with_output()
        })
        .expect("llvm-mc, LLVM's assembler, must be installed");
    // It warns about each word that isn't an instruction, by line, and prints the rest in order.
    let stderr = String::from_utf8(output.stderr).unwrap();
    let mut invalid = vec![false; words.len()];
    for line in stderr.lines().filter(|line| line.contains("invalid instruction encoding")) {
        let number: usize = line.split(':').nth(1).and_then(|number| number.parse().ok()).unwrap_or_else(|| panic!("a warning without a line: {line}"));
        invalid[number - 1] = true;
    }
    let stdout = String::from_utf8(output.stdout).unwrap();
    let mut texts = stdout.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('.'));
    let found: Vec<Option<String>> = invalid.iter().map(|&invalid| if invalid { None } else { texts.next().map(|text| text.replace('\t', " ")) }).collect();
    assert!(texts.next().is_none(), "llvm-mc printed more instructions than it read");
    found
}

/// The same words every run, spread over the whole space.
fn sample(count: usize) -> Vec<u32> {
    let mut state: u64 = 0x4b69_7473_756e_6521;
    (0..count)
        .map(|_| {
            // Knuth's MMIX constants, keeping the high half, which is the more random.
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 32) as u32
        })
        .collect()
}

/// How LLVM reads words that aren't instructions on the Pi, or are only by Arm's older data.
/// Registers Arm says should be all ones or all zeros, which the Pi ignores and LLVM reads,
/// but which Arm's current data fixes, as later extensions took the other values: the
/// exclusive and acquire-release loads and stores (`cas` took `Rs`), `smulh` and `umulh`, and
/// comparisons with zero. And spaces LLVM doesn't limit to their extensions: system registers
/// with `op0` 0, 128-bit ones, `sysp` and `rprfm`.
fn llvm_reads_loosely(text: &str) -> bool {
    let mnemonic = text.split(' ').next().unwrap();
    let should_be = ["ldar", "ldarb", "ldarh", "ldaxp", "ldaxr", "ldaxrb", "ldaxrh", "ldxp", "ldxr", "ldxrb", "ldxrh"]
        .iter()
        .chain(&["stlr", "stlrb", "stlrh", "stlxp", "stlxr", "stlxrb", "stlxrh", "stxp", "stxr", "stxrb", "stxrh", "smulh", "umulh"])
        .any(|each| *each == mnemonic)
        || (mnemonic.starts_with("fcmp") && text.ends_with("#0.0"));
    let unlimited = ["mrrs", "msrr", "sysp", "rprfm"].contains(&mnemonic) || (["mrs", "msr"].contains(&mnemonic) && text.contains("S0_"));
    should_be || unlimited
}

/// The aliases LLVM prints for an encoding's words, where it prefers one.
fn aliases(mnemonic: &str) -> &'static [&'static str] {
    match mnemonic {
        "movz" | "movn" | "orr" | "ins" | "dup" | "umov" => &["mov"],
        "orn" => &["mvn"],
        "bfm" => &["bfi", "bfxil", "bfc"],
        "sbfm" => &["sbfx", "sbfiz", "asr", "sxtb", "sxth", "sxtw"],
        "ubfm" => &["ubfx", "ubfiz", "lsr", "lsl", "uxtb", "uxth"],
        "subs" => &["cmp", "negs"],
        "adds" => &["cmn"],
        "ands" => &["tst"],
        "sub" => &["neg"],
        "madd" => &["mul"],
        "msub" => &["mneg"],
        "smaddl" => &["smull"],
        "smsubl" => &["smnegl"],
        "umaddl" => &["umull"],
        "umsubl" => &["umnegl"],
        "asrv" => &["asr"],
        "lslv" => &["lsl"],
        "lsrv" => &["lsr"],
        "rorv" => &["ror"],
        "extr" => &["ror"],
        "csinc" => &["cinc", "cset"],
        "csinv" => &["cinv", "csetm"],
        "csneg" => &["cneg"],
        "sys" => &["ic", "dc", "at", "tlbi"],
        "sbc" => &["ngc"],
        "sbcs" => &["ngcs"],
        "not" => &["mvn"],
        _ => &[],
    }
}

/// Whether LLVM's mnemonic is the encoding's own, Arm's way of writing it aside, or an alias.
fn same_or_alias(theirs: &str, ours: &str) -> bool {
    let without_choices = ours.replace("{2}", "");
    theirs == without_choices || theirs == ours.replace("{2}", "2") || (ours == "b.<cond>" && theirs.starts_with("b.")) || aliases(ours).contains(&theirs)
}

/// Of the words we recognize, at most this many in a thousand may be ones LLVM doesn't
/// read: values Arm's fine print reserves, which its open data leaves out, such as a 32-bit
/// shift by 32 or more. About 80 in a thousand, in release 2026-09.
const MOST_RESERVED_PER_THOUSAND: usize = 90;

#[test]
fn recognizes_every_word_llvm_reads_on_the_pi_and_calls_it_what_llvm_does() {
    let words = sample(200_000);
    let llvm = llvm_disassembles(&words);
    let (mut recognized, mut reserved) = (0, 0);
    for (&word, text) in words.iter().zip(&llvm) {
        match (recognize(word), text) {
            (Some(encoding), Some(text)) => {
                recognized += 1;
                let theirs = text.split(' ').next().unwrap();
                assert!(same_or_alias(theirs, encoding.mnemonic()), "{word:#010x}: llvm-mc reads {text}, but it's recognized as {}", encoding.name());
            }
            (Some(_), None) => {
                recognized += 1;
                reserved += 1;
            }
            (None, Some(text)) => assert!(llvm_reads_loosely(text), "{word:#010x}: llvm-mc reads {text}, but it isn't recognized"),
            (None, None) => {}
        }
    }
    assert!(reserved * 1000 <= recognized * MOST_RESERVED_PER_THOUSAND, "{reserved} of {recognized} recognized words aren't instructions to llvm-mc");
}

/// What `llvm-mc` encodes a line as, with every extension, for words to look up.
fn encoded(line: &str) -> u32 {
    let output = Command::new("llvm-mc")
        .args(["-triple=aarch64", "-mattr=+all", "-show-encoding"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(format!("{line}\n").as_bytes())?;
            child.wait_with_output()
        })
        .expect("llvm-mc, LLVM's assembler, must be installed");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let bytes = stdout.split_once("encoding: [").unwrap_or_else(|| panic!("llvm-mc can't encode {line}")).1.split(']').next().unwrap();
    let bytes: Vec<u8> = bytes.split(',').map(|byte| u8::from_str_radix(byte.trim().trim_start_matches("0x"), 16).unwrap()).collect();
    u32::from_le_bytes(bytes.try_into().unwrap())
}

fn name_of(line: &str) -> Option<&'static str> {
    recognize(encoded(line)).map(|encoding| encoding.name())
}

#[test]
fn a_specific_hint_is_itself_and_any_other_is_hint() {
    assert_eq!(name_of("nop"), Some("NOP_HI_hints"));
    assert_eq!(name_of("wfi"), Some("WFI_HI_hints"));
    // Pointer authentication, which the Pi hasn't, so to it a plain hint.
    assert_eq!(name_of("xpaclri"), Some("HINT_HM_hints"));
}

#[test]
fn what_the_pi_has_is_recognized_and_later_extensions_are_not() {
    assert_eq!(name_of("crc32b w0, w1, w2"), Some("CRC32B_32C_dp_2src"));
    assert_eq!(name_of("fmadd s0, s1, s2, s3"), Some("FMADD_S_floatdp3"));
    // Cryptography, which the Pi 4 was built without; atomics from Armv8.1; and SVE.
    assert_eq!(name_of("aese v0.16b, v1.16b"), None);
    assert_eq!(name_of("ldadd w0, w1, [x2]"), None);
    assert_eq!(name_of("add z0.s, z1.s, z2.s"), None);
}

#[test]
fn a_test_on_a_field_tells_two_encodings_apart() {
    // A register of 31 makes it the immediate form.
    assert_eq!(name_of("ld1 { v0.16b }, [x0], x1"), Some("LD1_asisdlsep_R1_r1"));
    assert_eq!(name_of("ld1 { v0.16b }, [x0], #16"), Some("LD1_asisdlsep_I1_i1"));
    // `prfm` excludes the operations from 24 up, which belong to `rprfm`, a later extension.
    let prfm = encoded("prfm pldl1keep, [x0, x1]");
    assert_eq!(recognize(prfm).map(|encoding| encoding.name()), Some("PRFM_P_ldst_regoff"));
    let operation_24 = prfm | 24;
    assert_eq!(recognize(operation_24).map(|encoding| encoding.name()), None);
}

#[test]
fn an_encoding_has_its_mnemonic_and_fields_under_arms_names() {
    let encoding = recognize(encoded("fmadd s0, s1, s2, s3")).unwrap();
    assert_eq!(encoding.mnemonic(), "fmadd");
    let fields: Vec<(&str, u8, u8)> = encoding.fields().map(|(name, field)| (name, field.start, field.width)).collect();
    assert_eq!(fields, [("Rm", 16, 5), ("Ra", 10, 5), ("Rn", 5, 5), ("Rd", 0, 5)]);
    assert_eq!(recognize(encoded("smull2 v0.4s, v1.8h, v2.8h")).unwrap().mnemonic(), "smull{2}");
}
