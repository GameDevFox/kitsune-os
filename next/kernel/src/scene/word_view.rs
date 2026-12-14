//! An instruction word up close: its assembly, its form's name, its 32 bits coloured by
//! operand, and each operand's value. The Assembly editor's right-hand panel, and the memory
//! viewer's for the cursor's word in the instructions view. A word Kitsune only recognizes
//! shows its mnemonic, its encoding's name, and its bits coloured by field, under Arm's
//! names, with no values, as what they mean isn't known.

use core::fmt::Write;

use aarch64::{alias, decode, recognize, Encoding, Form, Operand, MAX_OPERANDS};
use editor::{write_word, Text};

use crate::text;
use crate::video::{Color, Framebuffer};

const CELL_WIDTH: usize = 16;
const ROW_HEIGHT: usize = 30;
const TEXT_COLOR: Color = 0xFFE0_E0E0;
const DIM: Color = 0xFF80_8080;
const ACCENT: Color = 0xFFFB_923C;
/// Bits no operand holds, which say which form it is.
pub const FIXED_BITS: Color = 0xFF40_4040;

/// The bits, as boxes, from bit 31 on the left.
const BITS: u8 = 32;
const BIT_WIDTH: usize = 26;
const BIT_HEIGHT: usize = 40;
/// Rows down from the top: the form's name, the bit numbers, the bits, the operands.
const FORM_ROW: usize = 1;
const BIT_NUMBERS_ROW: usize = 2;
const BITS_ROW: usize = 3;
const OPERANDS_ROW: usize = 6;
/// Around the chosen operand's bits.
const OUTLINE: usize = 3;
/// Where an operand's value goes, after its swatch and its kind.
const OPERAND_VALUE_COLUMN: usize = 18;
const SWATCH: usize = 16;
/// Every fourth bit is numbered.
const BIT_NUMBER_EVERY: u8 = 4;
/// After a recognized encoding's name.
const RECOGNIZED_ONLY: &str = "   recognized, not read";
/// Each operand's bits, in order. A recognized encoding's fields, which can be more, go
/// round them again, as they run in order along the word, so neighbours still differ.
pub const FIELD_COLORS: [Color; MAX_OPERANDS] = [0xFF1E_5AA8, 0xFF2E_8B57, 0xFF8E_44AD, 0xFFB8_860B, 0xFFC0_392B];

/// What an operand's value shows in place of its own, if anything: the editor's typing.
pub type Shown = Text<32>;

/// Which of its forms a word is, from 0, of how many, and whether that's what's chosen, for
/// the editor, which can switch between them.
#[derive(Clone, Copy)]
pub struct Forms {
    pub place: usize,
    pub count: usize,
    pub chosen: bool,
}

/// The form's row, then a blank one, before the operands.
const FORM_ROWS: usize = 2;

fn put(framebuffer: &Framebuffer, left: usize, row: usize, text: &[u8], color: Color) {
    text::draw_scaled(framebuffer, left, row * ROW_HEIGHT, 1, text, color);
}

fn kind(operand: &Operand) -> &'static [u8] {
    match operand {
        Operand::Register { .. } => b"register",
        Operand::Unsigned { .. } => b"number",
        Operand::Steps { .. } => b"shift",
        Operand::Offset { .. } => b"branch offset",
        Operand::Signed { .. } => b"offset",
        Operand::Address { page: false, .. } => b"address offset",
        Operand::Address { page: true, .. } => b"page offset",
        Operand::Bitmask { .. } => b"bit pattern",
        Operand::TestBit { .. } => b"bit number",
        Operand::ShiftType { .. } => b"shift type",
        Operand::Condition { .. } => b"condition",
        Operand::SystemRegister(_) => b"system register",
        Operand::Barrier { .. } => b"barrier option",
        Operand::Pstate(_) => b"PSTATE field",
    }
}

/// Which operand bit `bit` belongs to, if any.
fn operand_at(form: &Form, bit: u8) -> Option<usize> {
    form.operands.iter().position(|operand| match operand {
        Operand::Register { field, .. }
        | Operand::Unsigned { field, .. }
        | Operand::Steps { field, .. }
        | Operand::Offset { field }
        | Operand::Signed { field, .. }
        | Operand::ShiftType { field, .. }
        | Operand::Condition { field }
        | Operand::Barrier { field, .. } => field.holds(bit),
        Operand::SystemRegister(fields) => fields.iter().any(|field| field.holds(bit)),
        Operand::Pstate(fields) => fields.iter().any(|field| field.holds(bit)),
        Operand::Address { low, high, .. } | Operand::TestBit { low, high } => low.holds(bit) || high.holds(bit),
        Operand::Bitmask { n, immr, imms, .. } => [n, immr, imms].iter().any(|field| field.holds(bit)),
    })
}

/// Which of a recognized encoding's fields bit `bit` belongs to, if any.
fn field_at(encoding: &Encoding, bit: u8) -> Option<usize> {
    encoding.fields().position(|(_, field)| field.holds(bit))
}

/// `word` up close from `left` and row `top`, with the operand `chosen` outlined, if one is,
/// and `instead` saying what an operand shows in place of its value, if anything. With
/// `forms`, a row above the operands says which form it is; when that's chosen, the fixed
/// bits, which decide it, are outlined.
pub fn draw(framebuffer: &Framebuffer, left: usize, top: usize, word: u32, chosen: Option<usize>, forms: Option<Forms>, instead: &dyn Fn(usize) -> Option<(Shown, Color)>) {
    let form = decode(word);
    let recognized = if form.is_none() { recognize(word) } else { None };
    let mut text = Text::<64>::new();
    let _ = match recognized {
        Some(encoding) => write!(text, "{} ...", encoding.mnemonic()),
        None => write_word(word, &mut text),
    };
    put(framebuffer, left, top, text.as_bytes(), ACCENT);
    if let Some(encoding) = recognized {
        let mut line = Text::<80>::new();
        let _ = write!(line, "{}{RECOGNIZED_ONLY}", encoding.name());
        put(framebuffer, left, top + FORM_ROW, line.as_bytes(), DIM);
    }
    if let Some((form, values)) = form {
        // Under an alias, the real instruction, which the bits are: "Aliases, both" in
        // `docs/vision.md`.
        let mut line = Text::<80>::new();
        if alias(form, &values[..form.operands.len()]).is_some() {
            let _ = line.write_str("is ");
            let _ = aarch64::write(form, &values[..form.operands.len()], &mut line);
            let _ = line.write_str("   ");
        }
        let _ = line.write_str(form.name);
        put(framebuffer, left, top + FORM_ROW, line.as_bytes(), DIM);
    }

    let bits_top = (top + BITS_ROW) * ROW_HEIGHT;
    for bit in (0..BITS).rev() {
        let bit_left = left + usize::from(BITS - 1 - bit) * BIT_WIDTH;
        if bit % BIT_NUMBER_EVERY == 0 || bit == BITS - 1 {
            let mut number = Text::<2>::new();
            let _ = write!(number, "{bit}");
            put(framebuffer, bit_left, top + BIT_NUMBERS_ROW, number.as_bytes(), DIM);
        }
        let operand = form.and_then(|(form, _)| operand_at(form, bit));
        let form_chosen = forms.is_some_and(|forms| forms.chosen) && form.is_some() && operand.is_none();
        if (operand.is_some() && operand == chosen) || form_chosen {
            framebuffer.fill_rect(bit_left, bits_top - OUTLINE, BIT_WIDTH, BIT_HEIGHT + 2 * OUTLINE, ACCENT);
        }
        let field = operand.or_else(|| recognized.and_then(|encoding| field_at(encoding, bit)));
        let color = field.map_or(FIXED_BITS, |field| FIELD_COLORS[field % FIELD_COLORS.len()]);
        framebuffer.fill_rect(bit_left + 1, bits_top, BIT_WIDTH - 2, BIT_HEIGHT, color);
        let digit = if word >> bit & 1 == 1 { b"1" } else { b"0" };
        let inset = (BIT_WIDTH - CELL_WIDTH) / 2;
        text::draw_scaled(framebuffer, bit_left + inset, bits_top + (BIT_HEIGHT - ROW_HEIGHT) / 2, 1, digit, TEXT_COLOR);
    }

    if let Some(encoding) = recognized {
        for (index, (name, _)) in encoding.fields().enumerate() {
            let row = top + OPERANDS_ROW + index;
            framebuffer.fill_rect(left, row * ROW_HEIGHT + (ROW_HEIGHT - SWATCH) / 2, SWATCH, SWATCH, FIELD_COLORS[index % FIELD_COLORS.len()]);
            put(framebuffer, left + 2 * CELL_WIDTH, row, name.as_bytes(), DIM);
        }
    }
    let Some((form, values)) = form else { return };
    let mut first_operand_row = top + OPERANDS_ROW;
    if let Some(forms) = forms {
        let row = first_operand_row;
        let color = if forms.chosen { ACCENT } else { DIM };
        framebuffer.fill_rect(left, row * ROW_HEIGHT + (ROW_HEIGHT - SWATCH) / 2, SWATCH, SWATCH, FIXED_BITS);
        put(framebuffer, left + 2 * CELL_WIDTH, row, b"form", color);
        let mut which = Shown::new();
        let _ = write!(which, "{}/{}", forms.place + 1, forms.count);
        put(framebuffer, left + OPERAND_VALUE_COLUMN * CELL_WIDTH, row, which.as_bytes(), if forms.chosen { ACCENT } else { TEXT_COLOR });
        first_operand_row += FORM_ROWS;
    }
    for (index, operand) in form.operands.iter().enumerate() {
        let row = first_operand_row + index;
        let is_chosen = chosen == Some(index);
        framebuffer.fill_rect(left, row * ROW_HEIGHT + (ROW_HEIGHT - SWATCH) / 2, SWATCH, SWATCH, FIELD_COLORS[index]);
        put(framebuffer, left + 2 * CELL_WIDTH, row, kind(operand), if is_chosen { ACCENT } else { DIM });
        let value_left = left + OPERAND_VALUE_COLUMN * CELL_WIDTH;
        let (shown, color) = instead(index).unwrap_or_else(|| {
            let mut value = Shown::new();
            let _ = operand.write(values[index], &mut value);
            (value, if is_chosen { ACCENT } else { TEXT_COLOR })
        });
        put(framebuffer, value_left, row, shown.as_bytes(), color);
    }
}
