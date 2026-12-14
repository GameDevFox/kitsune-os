//! Finds where a mouse's buttons and movement are in its reports, by reading its HID report
//! descriptor, HID 1.11 section 6.2.2, and decodes reports with that.
//!
//! A device's boot protocol has a fixed layout, but a device can accept SET_PROTOCOL(boot)
//! and carry on sending its own: the `1997:2433` dongle does, with a report number in front.
//! So, as Linux's `hid-core` does, mice are left in report protocol and read by what their
//! descriptor says. This reads only what a mouse needs: the report number, the buttons, and
//! relative X and Y. Wheels, media keys and absolute pointers are left for later.
//!
//! `keyboard` reads boot keyboard reports, which both dongles' keyboards do send.
#![cfg_attr(not(test), no_std)]

pub mod keyboard;
pub mod terminal;

/// Where one value sits in a report, after any report number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    pub bit: u32,
    pub bits: u32,
    pub signed: bool,
}

impl Field {
    /// The field's value in `data`, if `data` is long enough to hold it.
    fn read(&self, data: &[u8]) -> Option<i32> {
        let mut value: u32 = 0;
        for index in 0..self.bits {
            let bit = self.bit + index;
            let byte = *data.get((bit / BITS_PER_BYTE) as usize)?;
            value |= u32::from(byte >> (bit % BITS_PER_BYTE) & 1) << index;
        }
        if self.signed && self.bits < u32::BITS && value >> (self.bits - 1) & 1 != 0 {
            value |= u32::MAX << self.bits;
        }
        Some(value as i32)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseLayout {
    /// The number each mouse report starts with, if the descriptor numbers its reports.
    pub report_id: Option<u8>,
    /// Up to the first eight buttons, one bit each, button 1 lowest.
    pub buttons: Field,
    pub x: Field,
    pub y: Field,
}

/// What one report says: the buttons held, and the movement since the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Movement {
    pub buttons: u8,
    pub x: i32,
    pub y: i32,
}

impl MouseLayout {
    /// The boot protocol's layout, HID 1.11 appendix B.2, for a device without a usable
    /// descriptor.
    pub const BOOT: Self = Self {
        report_id: None,
        buttons: Field { bit: 0, bits: 3, signed: false },
        x: Field { bit: 8, bits: 8, signed: true },
        y: Field { bit: 16, bits: 8, signed: true },
    };

    /// Decodes a report. None if it's another report sharing the endpoint, or too short.
    pub fn decode(&self, report: &[u8]) -> Option<Movement> {
        let data = match self.report_id {
            Some(id) => report.strip_prefix(&[id])?,
            None => report,
        };
        Some(Movement { buttons: self.buttons.read(data)? as u8, x: self.x.read(data)?, y: self.y.read(data)? })
    }
}

const BITS_PER_BYTE: u32 = 8;

/// An item's prefix byte: its data size in the low two bits, where 3 means 4 bytes, its
/// type in the next two, and its tag in the high four. 0xFE starts a long item.
const SIZE_MASK: u8 = 0b11;
const FOUR_BYTES: usize = 4;
const TYPE_SHIFT: u8 = 2;
const TYPE_MASK: u8 = 0b11;
const TAG_SHIFT: u8 = 4;
const LONG_ITEM: u8 = 0xFE;
/// A long item's data size and tag follow its prefix.
const LONG_ITEM_HEADER: usize = 3;

const MAIN: u8 = 0;
const GLOBAL: u8 = 1;
const LOCAL: u8 = 2;

/// Main items.
const INPUT: u8 = 0x8;
const COLLECTION: u8 = 0xA;
const END_COLLECTION: u8 = 0xC;
/// An input item's first bit: constant, padding rather than data.
const CONSTANT: u32 = 1 << 0;
/// Its third: absolute rather than relative.
const RELATIVE: u32 = 1 << 2;
const APPLICATION: u32 = 0x01;

/// Global items.
const USAGE_PAGE: u8 = 0x0;
const LOGICAL_MINIMUM: u8 = 0x1;
const REPORT_SIZE: u8 = 0x7;
const REPORT_ID: u8 = 0x8;
const REPORT_COUNT: u8 = 0x9;
const PUSH: u8 = 0xA;
const POP: u8 = 0xB;

/// Local items.
const USAGE: u8 = 0x0;
const USAGE_MINIMUM: u8 = 0x1;
const USAGE_MAXIMUM: u8 = 0x2;
/// A four-byte usage carries its page in the high half.
const PAGE_SHIFT: u32 = 16;
const USAGE_MASK: u32 = 0xFFFF;

/// Usages, from the HID Usage Tables.
const GENERIC_DESKTOP: u32 = 0x01;
const BUTTON: u32 = 0x09;
const MOUSE: u32 = 0x02;
const X: u32 = 0x30;
const Y: u32 = 0x31;
const FIRST_BUTTON: u32 = 1;
const MOST_BUTTONS: u32 = 8;

/// Enough usages for any one main item a mouse has, and pushes deep enough for any real
/// descriptor.
const MOST_USAGES: usize = 16;
const STACK_DEPTH: usize = 4;
const REPORT_IDS: usize = 256;

#[derive(Clone, Copy, Default)]
struct Globals {
    page: u32,
    logical_minimum: i32,
    report_size: u32,
    report_count: u32,
    report_id: Option<u8>,
}

#[derive(Default)]
struct Locals {
    usages: [u32; MOST_USAGES],
    count: usize,
    minimum: Option<u32>,
    maximum: Option<u32>,
}

impl Locals {
    /// The full usage, page included, of the `index`th field of a main item.
    fn usage(&self, index: u32) -> Option<u32> {
        if self.count > 0 {
            return Some(self.usages[(index as usize).min(self.count - 1)]);
        }
        let minimum = self.minimum?;
        let maximum = self.maximum.unwrap_or(minimum);
        Some((minimum + index).min(maximum))
    }
}

/// An item's data, as unsigned and as sign-extended from its size.
fn item_data(bytes: &[u8]) -> (u32, i32) {
    let mut value: u32 = 0;
    for (index, &byte) in bytes.iter().enumerate() {
        value |= u32::from(byte) << (index as u32 * BITS_PER_BYTE);
    }
    let signed = match bytes.len() {
        1 => i32::from(value as u8 as i8),
        2 => i32::from(value as u16 as i16),
        _ => value as i32,
    };
    (value, signed)
}

/// Adds the page to a usage given without one.
fn full_usage(page: u32, data: u32, size: usize) -> u32 {
    if size == FOUR_BYTES { data } else { page << PAGE_SHIFT | data & USAGE_MASK }
}

struct Found {
    report_id: Option<u8>,
    buttons: Option<Field>,
    x: Option<Field>,
    y: Option<Field>,
}

/// Finds the first mouse application collection's report layout, with relative X and Y.
/// None if there's no mouse, or it doesn't move relatively.
pub fn mouse_layout(descriptor: &[u8]) -> Option<MouseLayout> {
    let mut globals = Globals::default();
    let mut stack = [Globals::default(); STACK_DEPTH];
    let mut pushed = 0;
    let mut locals = Locals::default();
    // Each report number's input bits so far, as fields are laid out per report.
    let mut offsets = [0u32; REPORT_IDS];
    let mut depth = 0u32;
    let mut mouse_depth = None;
    let mut found = Found { report_id: None, buttons: None, x: None, y: None };
    let mut at = 0;
    while at < descriptor.len() {
        let prefix = descriptor[at];
        if prefix == LONG_ITEM {
            at += LONG_ITEM_HEADER + usize::from(*descriptor.get(at + 1)?);
            continue;
        }
        let size = match prefix & SIZE_MASK {
            3 => FOUR_BYTES,
            size => usize::from(size),
        };
        let bytes = descriptor.get(at + 1..at + 1 + size)?;
        at += 1 + size;
        let (data, signed) = item_data(bytes);
        let tag = prefix >> TAG_SHIFT;
        match (prefix >> TYPE_SHIFT & TYPE_MASK, tag) {
            (GLOBAL, USAGE_PAGE) => globals.page = data,
            (GLOBAL, LOGICAL_MINIMUM) => globals.logical_minimum = signed,
            (GLOBAL, REPORT_SIZE) => globals.report_size = data,
            (GLOBAL, REPORT_COUNT) => globals.report_count = data,
            (GLOBAL, REPORT_ID) => globals.report_id = Some(data as u8),
            (GLOBAL, PUSH) => {
                *stack.get_mut(pushed)? = globals;
                pushed += 1;
            }
            (GLOBAL, POP) => {
                pushed = pushed.checked_sub(1)?;
                globals = stack[pushed];
            }
            (LOCAL, USAGE) if locals.count < MOST_USAGES => {
                locals.usages[locals.count] = full_usage(globals.page, data, size);
                locals.count += 1;
            }
            (LOCAL, USAGE_MINIMUM) => locals.minimum = Some(full_usage(globals.page, data, size)),
            (LOCAL, USAGE_MAXIMUM) => locals.maximum = Some(full_usage(globals.page, data, size)),
            (MAIN, COLLECTION) => {
                depth += 1;
                let mouse = GENERIC_DESKTOP << PAGE_SHIFT | MOUSE;
                if mouse_depth.is_none() && data == APPLICATION && locals.usage(0) == Some(mouse) {
                    mouse_depth = Some(depth);
                }
            }
            (MAIN, END_COLLECTION) => {
                if mouse_depth == Some(depth) {
                    break;
                }
                depth = depth.saturating_sub(1);
            }
            (MAIN, INPUT) => {
                let offset = &mut offsets[usize::from(globals.report_id.unwrap_or(0))];
                if mouse_depth.is_some() && data & CONSTANT == 0 {
                    note_fields(&mut found, &globals, &locals, *offset, data & RELATIVE != 0);
                }
                *offset += globals.report_size * globals.report_count;
            }
            _ => {}
        }
        if prefix >> TYPE_SHIFT & TYPE_MASK == MAIN {
            locals = Locals::default();
        }
    }
    let layout = MouseLayout { report_id: found.report_id, buttons: found.buttons?, x: found.x?, y: found.y? };
    Some(layout)
}

/// Records where an input item inside the mouse puts its buttons, X and Y.
fn note_fields(found: &mut Found, globals: &Globals, locals: &Locals, offset: u32, relative: bool) {
    let signed = globals.logical_minimum < 0;
    for index in 0..globals.report_count {
        let Some(usage) = locals.usage(index) else { return };
        let bit = offset + index * globals.report_size;
        let field = Field { bit, bits: globals.report_size, signed };
        let (page, number) = (usage >> PAGE_SHIFT, usage & USAGE_MASK);
        match (page, number) {
            (BUTTON, FIRST_BUTTON) if found.buttons.is_none() && globals.report_size == 1 => {
                let bits = (globals.report_count - index).min(MOST_BUTTONS);
                found.buttons = Some(Field { bit, bits, signed: false });
            }
            (GENERIC_DESKTOP, X) if found.x.is_none() && relative => found.x = Some(field),
            (GENERIC_DESKTOP, Y) if found.y.is_none() && relative => found.y = Some(field),
            _ => continue,
        }
        found.report_id = globals.report_id;
    }
}
