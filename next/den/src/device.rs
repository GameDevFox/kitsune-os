//! A program's load or store to a virtual device, read from its instruction, so that Kitsune
//! can carry it out in the device's place. A device's page is never mapped into Den, so every
//! access to it traps, as KVM's do. The CPU's syndrome would say which register and how wide,
//! but ARMv8.0 only promises that for an abort taken to EL2, and Den has the instruction
//! anyway. Only a load or store of one register is carried out: not a pair, nor an exclusive
//! or atomic one, which hardware registers seldom need.

use crate::Registers;

const ZERO_REGISTER: usize = 31;
const REGISTER_MASK: u32 = 0x1f;
const BASE_SHIFT: u32 = 5;
/// Bits 29 to 27 and 25 to 24 of "Load/store register", after Arm's encoding index, and bit
/// 26 clear for an integer register rather than a SIMD one.
const SINGLE_MASK: u32 = 0x3f00_0000;
const UNSIGNED_OFFSET: u32 = 0x3900_0000;
const OTHER_FORMS: u32 = 0x3800_0000;
/// Within `OTHER_FORMS`: bit 21 set and bits 11 to 10 `10` is a register offset; clear,
/// those bits say how the immediate's used.
const REGISTER_OFFSET_BIT: u32 = 1 << 21;
const INDEX_SHIFT: u32 = 10;
const INDEX_MASK: u32 = 0b11;
const UNSCALED: u32 = 0b00;
const POST_INDEX: u32 = 0b01;
const REGISTER_OFFSET: u32 = 0b10;
const PRE_INDEX: u32 = 0b11;
const IMMEDIATE_9_SHIFT: u32 = 12;
const IMMEDIATE_9_BITS: u32 = 9;
const SIZE_SHIFT: u32 = 30;
const OPC_SHIFT: u32 = 22;
const OPC_MASK: u32 = 0b11;
const STORE: u32 = 0b00;
const LOAD: u32 = 0b01;
/// A load sign-extending to an x register, then to a w one.
const LOAD_SIGNED_WIDE: u32 = 0b10;
const LOAD_SIGNED_NARROW: u32 = 0b11;
const DOUBLEWORD: u32 = 0b11;

/// `ESR_EL1`'s exception class, and the class of a data abort.
const CLASS_SHIFT: u64 = 26;
const CLASS_MASK: u64 = 0x3f;
const DATA_ABORT: u64 = 0x24;

/// Whether the exception with syndrome `cause` was a data abort from user mode, as an access
/// to a virtual device is.
pub fn data_abort(cause: u64) -> bool {
    cause >> CLASS_SHIFT & CLASS_MASK == DATA_ABORT
}

/// One load or store, with what it does to its base register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Access {
    pub write: bool,
    /// The register loaded into or stored from, where 31 is the zero register.
    pub register: usize,
    pub bytes: usize,
    pub sign_extends: bool,
    /// The register loaded is an x register, not a w one.
    pub wide: bool,
    /// The base register, and what it holds afterwards, for a form that changes it.
    pub writeback: Option<(usize, u64)>,
}

impl Access {
    /// The access `word` makes to `address`, the one it faulted on, if it's a load or store of
    /// one register.
    pub fn decode(word: u32, address: u64) -> Option<Self> {
        let index = word >> INDEX_SHIFT & INDEX_MASK;
        let writeback = match word & SINGLE_MASK {
            UNSIGNED_OFFSET => None,
            OTHER_FORMS if word & REGISTER_OFFSET_BIT != 0 => (index == REGISTER_OFFSET).then_some(None)?,
            OTHER_FORMS => match index {
                UNSCALED => None,
                PRE_INDEX => Some(address),
                // The access is at the base itself, which then moves on by the immediate.
                POST_INDEX => Some(address.wrapping_add(immediate_9(word) as u64)),
                _ => return None,
            },
            _ => return None,
        };
        let size = word >> SIZE_SHIFT;
        let (write, sign_extends, wide) = match word >> OPC_SHIFT & OPC_MASK {
            STORE => (true, false, size == DOUBLEWORD),
            LOAD => (false, false, size == DOUBLEWORD),
            // A doubleword's are prefetches and nothing.
            LOAD_SIGNED_WIDE if size != DOUBLEWORD => (false, true, true),
            LOAD_SIGNED_NARROW if size < DOUBLEWORD - 1 => (false, true, false),
            _ => return None,
        };
        let base = (word >> BASE_SHIFT & REGISTER_MASK) as usize;
        Some(Self { write, register: (word & REGISTER_MASK) as usize, bytes: 1 << size, sign_extends, wide, writeback: writeback.map(|value| (base, value)) })
    }

    /// The value a store writes, from `registers`.
    pub fn stored(&self, registers: &Registers) -> u64 {
        let value = if self.register == ZERO_REGISTER { 0 } else { registers.x[self.register] };
        value & mask(self.bytes)
    }

    /// Finishes the access in `registers`: puts `loaded` in the register a load names, as wide
    /// as it says, and moves the base register on for a form that does. The program counter
    /// is the caller's.
    pub fn finish(&self, registers: &mut Registers, loaded: u64) {
        if !self.write && self.register != ZERO_REGISTER {
            let bits = self.bytes as u32 * u8::BITS;
            let value = loaded & mask(self.bytes);
            let value = if self.sign_extends && bits < u64::BITS { ((value << (u64::BITS - bits)) as i64 >> (u64::BITS - bits)) as u64 } else { value };
            registers.x[self.register] = if self.wide { value } else { value & u64::from(u32::MAX) };
        }
        if let Some((base, value)) = self.writeback {
            // The base is sp when it's 31.
            if base == ZERO_REGISTER {
                registers.sp = value;
            } else {
                registers.x[base] = value;
            }
        }
    }
}

fn mask(bytes: usize) -> u64 {
    if bytes >= size_of::<u64>() { u64::MAX } else { (1 << (bytes as u32 * u8::BITS)) - 1 }
}

/// The signed 9-bit immediate of an unscaled, pre- or post-indexed form.
fn immediate_9(word: u32) -> i64 {
    let field = (word >> IMMEDIATE_9_SHIFT) & ((1 << IMMEDIATE_9_BITS) - 1);
    ((field << (u32::BITS - IMMEDIATE_9_BITS)) as i32 >> (u32::BITS - IMMEDIATE_9_BITS)) as i64
}
