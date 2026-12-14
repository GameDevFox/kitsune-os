//! The display engine, the HVS, which the firmware sets up and otherwise owns. Only channel
//! 1's display list is switched here, to flip between two buffers as `hvs` explains; every
//! other register is only read. See "Flipping display lists ourselves" in
//! `docs/hardware-notes.md`.

use core::ptr::{read_volatile, write_volatile};

use hvs::LIST_WORDS;

use crate::video::Framebuffer;

const HVS: usize = 0xFE40_0000;
/// The list channel 1 is to show, from the start of the next frame.
const DISPLIST1: usize = HVS + 0x24;
/// The list channel 1 is showing.
const DISPLACT1: usize = HVS + 0x34;
const DISPSTAT1: usize = HVS + 0x58;
const LINE_MASK: u32 = 0xFFF;
/// The Pi 4's list memory, `SCALER5_DLIST_START` in Linux, counted in words.
const LISTS: usize = HVS + 0x4000;
const WORD_BYTES: usize = 4;
/// Past the firmware's five list slots of 0x330 words, from word 4, which end at 0xff4:
/// 12 words it never uses, room for one list of one plane.
pub const OUR_LIST: u32 = 0xff4;
/// How the HVS addresses RAM without its cache, which is how the firmware's lists do.
const BUS_UNCACHED_ALIAS: u32 = 0xC000_0000;

fn read(address: usize) -> u32 {
    // SAFETY: an HVS register or list word, which the MMU maps as device memory.
    unsafe { read_volatile(address as *const u32) }
}

fn write(address: usize, value: u32) {
    // SAFETY: as in `read`.
    unsafe { write_volatile(address as *mut u32, value) }
}

fn list_word(list: u32, index: usize) -> usize {
    LISTS + (list as usize + index) * WORD_BYTES
}

/// The list channel 1 is to show from the next frame, by its first word.
pub fn list() -> u32 {
    read(DISPLIST1)
}

/// The list channel 1 is showing now.
pub fn shown_list() -> u32 {
    read(DISPLACT1)
}

/// The line being sent out, 0 at the top of a frame.
pub fn line() -> u32 {
    read(DISPSTAT1) & LINE_MASK
}

pub fn read_list(list: u32) -> [u32; LIST_WORDS] {
    core::array::from_fn(|index| read(list_word(list, index)))
}

pub fn write_list(list: u32, words: &[u32; LIST_WORDS]) {
    for (index, &value) in words.iter().enumerate() {
        write(list_word(list, index), value);
    }
}

/// Has channel 1 show `list` from the start of the next frame.
pub fn show_list(list: u32) {
    write(DISPLIST1, list);
}

/// Where the HVS sees a framebuffer's pixels.
pub fn bus_address(framebuffer: &Framebuffer) -> u32 {
    super::physical_address(framebuffer) as u32 | BUS_UNCACHED_ALIAS
}
