//! Throwaway kernel module: flips between two buffers by switching the HVS's display list,
//! as Linux's full KMS driver does, rather than through the mailbox. See run.py here.
//!
//! The firmware's list for our framebuffer is copied to words the firmware's own slots never
//! reach, with the pixel pointer moved to the second buffer. A flip writes `SCALER_DISPLIST1`,
//! and the HVS should switch at the start of the next frame, which `SCALER_DISPLACT1` shows.

use core::ptr::{read_volatile, write_volatile};

use crate::board;
use crate::video::Framebuffer;

const HVS: usize = 0xFE40_0000;
const DISPLIST1: usize = HVS + 0x24;
const DISPLACT1: usize = HVS + 0x34;
const DISPSTAT1: usize = HVS + 0x58;
/// The Pi 4's lists start here, `SCALER5_DLIST_START` in Linux.
const LISTS: usize = HVS + 0x4000;
/// Past the firmware's five slots of 0x330 words, from word 4, which end at 0xff4.
const OUR_LIST: u32 = 0xff4;
const LIST_WORDS_FREE: usize = 12;
const END_OF_LIST: u32 = 0x8000_0000;
/// Words the HVS writes as it scans, which Linux starts at this.
const CONTEXT: u32 = 0xc0c0_c0c0;
const POINTER_WORD: usize = 5;
const CONTEXT_WORDS: [usize; 2] = [4, 6];
const LINE_MASK: u32 = 0xFFF;
/// A drop this large in the line counter means a new frame started.
const WRAP_DROP: u32 = 100;
const LATCH_TIMEOUT_US: u32 = 100_000;
const SLOW_FLIP_US: u32 = 500_000;
/// The firmware applies a new framebuffer a while after the mailbox call returns.
const SETTLE_TIMEOUT_US: u32 = 5_000_000;
/// From the CPU's uncached view of RAM to the HVS's: the bus's uncached alias.
const CPU_UNCACHED_VIEW: u32 = 0x4000_0000;
const BUS_UNCACHED_ALIAS: u32 = 0xC000_0000;

const BLUE: u32 = 0xFF00_0040;
const RED: u32 = 0xFF40_0000;

fn read(address: usize) -> u32 {
    // SAFETY: an HVS register or list word, always mapped.
    unsafe { read_volatile(address as *const u32) }
}

fn write(address: usize, value: u32) {
    // SAFETY: as above.
    unsafe { write_volatile(address as *mut u32, value) }
}

fn word(list: u32, index: usize) -> usize {
    LISTS + (list as usize + index) * 4
}

fn delay(microseconds: u32) {
    let start = board::microseconds();
    while board::microseconds().wrapping_sub(start) < microseconds {}
}

fn line() -> u32 {
    read(DISPSTAT1) & LINE_MASK
}

fn wait_new_frame() {
    let mut last = line();
    loop {
        let now = line();
        if now + WRAP_DROP < last {
            return;
        }
        last = now;
    }
}

/// Copies the firmware's list, pointing at `offset` bytes further on. Returns its length.
fn build_list(firmware: u32, offset: u32) -> Option<usize> {
    let length = (0..LIST_WORDS_FREE).position(|index| read(word(firmware, index)) == END_OF_LIST)? + 1;
    for index in 0..length {
        write(word(OUR_LIST, index), read(word(firmware, index)));
    }
    write(word(OUR_LIST, POINTER_WORD), read(word(firmware, POINTER_WORD)) + offset);
    for index in CONTEXT_WORDS {
        write(word(OUR_LIST, index), CONTEXT);
    }
    Some(length)
}

#[derive(Default)]
struct Flips {
    count: u32,
    late: u32,
    most_latch_us: u32,
    /// Lines from the top when each flip took, the largest seen: a flip that takes at the
    /// start of a frame should be near 0.
    most_latch_line: u32,
    overridden: u32,
}

impl Flips {
    /// Points the HVS at `list`, then waits for it to take.
    fn flip(&mut self, list: u32, expected_now: u32) {
        if read(DISPLIST1) != expected_now {
            self.overridden += 1;
        }
        let start = board::microseconds();
        write(DISPLIST1, list);
        loop {
            let took = board::microseconds().wrapping_sub(start);
            if read(DISPLACT1) == list {
                let at = line();
                self.most_latch_us = self.most_latch_us.max(took);
                self.most_latch_line = self.most_latch_line.max(at);
                break;
            }
            if took > LATCH_TIMEOUT_US {
                self.late += 1;
                break;
            }
        }
        self.count += 1;
    }

    fn print(&self) {
        println!(
            "flips={} late={} most_latch_us={} most_latch_line={} overridden={}",
            self.count, self.late, self.most_latch_us, self.most_latch_line, self.overridden
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Hold,
    Slow,
    EveryFrame,
}

pub fn run(framebuffer: &Framebuffer) -> ! {
    framebuffer.fill(BLUE);
    let second = Framebuffer { base: framebuffer.base + framebuffer.height * framebuffer.pitch, ..*framebuffer };
    second.fill(RED);
    // Wait for the firmware's list to show the buffer it just gave us, or it's stale.
    let bus = (framebuffer.base as u32 - CPU_UNCACHED_VIEW) | BUS_UNCACHED_ALIAS;
    let start = board::microseconds();
    while read(word(read(DISPLIST1), POINTER_WORD)) != bus {
        if board::microseconds().wrapping_sub(start) > SETTLE_TIMEOUT_US {
            println!("NO LIST: the firmware's list never pointed at {bus:#x}");
            loop {}
        }
    }
    println!("the firmware's list pointed at the new buffer after {} us", board::microseconds().wrapping_sub(start));
    let firmware = read(DISPLIST1);
    let offset = (framebuffer.height * framebuffer.pitch) as u32;
    let firmware_words: [u32; LIST_WORDS_FREE] = core::array::from_fn(|index| read(word(firmware, index)));
    let Some(length) = build_list(firmware, offset) else {
        println!("NO LIST: no end within {LIST_WORDS_FREE} words of {firmware:#x}");
        loop {}
    };
    print!("firmware list at {firmware:#x}:");
    for value in &firmware_words[..length] {
        print!(" {value:08x}");
    }
    print!("\nour list at {OUR_LIST:#x}:");
    for index in 0..length {
        print!(" {:08x}", read(word(OUR_LIST, index)));
    }
    println!("\nREADY");

    let mut mode = Mode::Hold;
    let mut showing_ours = false;
    let mut flips = Flips::default();
    loop {
        match board::console_try_read() {
            Some(b's') => mode = Mode::Slow,
            Some(b'e') => mode = Mode::EveryFrame,
            Some(b'h') => {
                mode = Mode::Hold;
                if showing_ours {
                    flips.flip(firmware, OUR_LIST);
                    showing_ours = false;
                }
                let unchanged = (0..length).all(|index| read(word(firmware, index)) == firmware_words[index] || CONTEXT_WORDS.contains(&index));
                flips.print();
                println!("firmware list unchanged: {unchanged}; DISPLIST1={:#x}", read(DISPLIST1));
                print!("our list now:");
                for index in 0..length {
                    print!(" {:08x}", read(word(OUR_LIST, index)));
                }
                println!("\nHELD");
                flips = Flips::default();
            }
            _ => {}
        }
        match mode {
            Mode::Hold => continue,
            Mode::Slow => delay(SLOW_FLIP_US),
            // Mid-frame on purpose: the HVS should still switch only at the next frame.
            Mode::EveryFrame => {
                wait_new_frame();
                while line() < framebuffer.height as u32 / 2 {}
            }
        }
        let (to, from) = if showing_ours { (firmware, OUR_LIST) } else { (OUR_LIST, firmware) };
        flips.flip(to, from);
        showing_ours = !showing_ours;
    }
}
