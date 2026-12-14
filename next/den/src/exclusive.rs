//! The exclusive loads and stores, `ldxr` and `stxr` and their kin, carried out by Kitsune
//! when a program's stepped. Each step returns from an exception, which on the A72 clears the
//! CPU's exclusive monitor, so a stepped `stxr` always fails and a retry loop never ends:
//! measured on the Pi on 2026-12-13, and why GDB steps over these sequences whole. Doing them
//! here, with a monitor of our own, behaves as the CPU does at full speed. With threads, each
//! has its own, which a write by the other to what it watches clears, as another core's does:
//! clearing it on every switch instead, as an OS does, never lets a store through when the
//! threads take turns an instruction at a time.

use crate::{Registers, Why, MEMORY};

/// `size:001000:o2:L:o1:Rs:o0:Rt2:Rn:Rt`, with o2 and o1 0 for a single register, and Rt2 all
/// ones, from the Arm Architecture Reference Manual's "Load/store exclusive register".
const CLASS_MASK: u32 = 0x3fa0_7c00;
const CLASS: u32 = 0x0800_7c00;
const LOAD_BIT: u32 = 1 << 22;
const SIZE_SHIFT: u32 = 30;
const FIELD_MASK: u32 = 0x1f;
const RS_SHIFT: u32 = 16;
const RN_SHIFT: u32 = 5;
const ZERO_OR_SP: usize = 31;
const INSTRUCTION_BYTES: u64 = 4;

/// The address and size an exclusive load marked, which only a store of the same may use.
pub type Reservation = Option<(u64, usize)>;

/// What carrying one out came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It ran, and the program can go on from the next instruction.
    Ran,
    /// It couldn't, for the same reason the CPU would have given.
    Stopped(Why),
}

/// Carries out `word` if it's an exclusive load or store, on `registers` and `own`, the
/// program's memory from `MEMORY`, with `reservation` as the monitor. `None` if it's anything
/// else, for the CPU to run.
pub fn emulate(word: u32, registers: &mut Registers, own: &mut [u8], reservation: &mut Reservation) -> Option<Outcome> {
    if word & CLASS_MASK != CLASS {
        return None;
    }
    let bytes = 1usize << (word >> SIZE_SHIFT);
    let rt = (word & FIELD_MASK) as usize;
    let rn = (word >> RN_SHIFT & FIELD_MASK) as usize;
    let address = if rn == ZERO_OR_SP { registers.sp } else { registers.x[rn] };
    let place = address.checked_sub(MEMORY).map(|offset| offset as usize).filter(|&offset| offset.checked_add(bytes).is_some_and(|end| end <= own.len()) && offset % bytes == 0);
    if word & LOAD_BIT != 0 {
        let Some(place) = place else { return Some(Outcome::Stopped(Why::Read { address })) };
        let mut value = [0; 8];
        value[..bytes].copy_from_slice(&own[place..place + bytes]);
        set(registers, rt, u64::from_le_bytes(value));
        *reservation = Some((address, bytes));
    } else {
        let Some(place) = place else { return Some(Outcome::Stopped(Why::Wrote { address })) };
        let rs = (word >> RS_SHIFT & FIELD_MASK) as usize;
        let held = reservation.take() == Some((address, bytes));
        if held {
            let value = if rt == ZERO_OR_SP { 0 } else { registers.x[rt] };
            own[place..place + bytes].copy_from_slice(&value.to_le_bytes()[..bytes]);
        }
        set(registers, rs, u64::from(!held));
    }
    registers.pc += INSTRUCTION_BYTES;
    Some(Outcome::Ran)
}

/// The bytes `reservation` watches, as they are in `own`, so a write by another thread can be
/// seen by comparing them before and after its step, as another core's write clears a
/// reservation.
pub fn watched(own: &[u8], reservation: &Reservation) -> Option<[u8; 8]> {
    let (address, bytes) = (*reservation)?;
    let place = address.checked_sub(MEMORY)? as usize;
    let mut value = [0; 8];
    value[..bytes].copy_from_slice(own.get(place..place + bytes)?);
    Some(value)
}

/// Writes register `index`, where 31 is the zero register, which ignores it.
fn set(registers: &mut Registers, index: usize, value: u64) {
    if index != ZERO_OR_SP {
        registers.x[index] = value;
    }
}
