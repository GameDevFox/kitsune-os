//! Display lists for the Pi 4's display engine, the HVS, which scans out whatever list
//! `SCALER_DISPLIST1` points at and switches lists only at the start of a frame. Linux's
//! full KMS driver double-buffers this way, and so does the kernel: see "Flipping display
//! lists ourselves" in `docs/hardware-notes.md`.
//!
//! The firmware builds the list for the framebuffer it gives out. Rather than build one
//! from nothing, a second list is a copy of it showing other pixels, so only lists shaped
//! as the firmware's has been seen to be are accepted: one unscaled plane, then the end.
#![cfg_attr(not(test), no_std)]

/// Ends a list.
pub const END: u32 = 0x8000_0000;
/// The words of one unscaled RGB plane, as `vc4_plane.c` lays them out for the Pi 4.
pub const PLANE_WORDS: usize = 8;
/// One plane, then the end.
pub const LIST_WORDS: usize = PLANE_WORDS + 1;
/// What context words start as, which the HVS then writes as it scans, as Linux has them.
pub const CONTEXT_START: u32 = 0xc0c0_c0c0;

const CONTROL_VALID: u32 = 1 << 30;
const CONTROL_SIZE_SHIFT: u32 = 24;
const CONTROL_SIZE_MASK: u32 = 0x3F;
/// After the control, position, control 2 and size words: the context, the pixels, their
/// context, then the pitch.
const POSITION_CONTEXT: usize = 4;
const POINTER: usize = 5;
const POINTER_CONTEXT: usize = 6;

/// Why a list can't be copied.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// Its first word isn't a valid plane's control word.
    NotAPlane,
    /// Its plane isn't the unscaled kind of `PLANE_WORDS`, or more follows it.
    NotOneUnscaledPlane,
}

/// The bus address of the pixels a list of one unscaled plane shows.
pub fn pixels(list: &[u32; LIST_WORDS]) -> u32 {
    list[POINTER]
}

/// The same list as `firmware`, showing the pixels at bus address `pixels` instead.
pub fn showing(firmware: &[u32; LIST_WORDS], pixels: u32) -> Result<[u32; LIST_WORDS], Refused> {
    let control = firmware[0];
    if control & CONTROL_VALID == 0 {
        return Err(Refused::NotAPlane);
    }
    let size = (control >> CONTROL_SIZE_SHIFT) & CONTROL_SIZE_MASK;
    if size as usize != PLANE_WORDS || firmware[PLANE_WORDS] != END {
        return Err(Refused::NotOneUnscaledPlane);
    }
    let mut list = *firmware;
    list[POINTER] = pixels;
    list[POSITION_CONTEXT] = CONTEXT_START;
    list[POINTER_CONTEXT] = CONTEXT_START;
    Ok(list)
}
