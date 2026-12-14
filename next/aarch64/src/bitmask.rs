//! The numbers logical operations such as `and` take: not any number, but a run of ones,
//! rotated within an element of 2, 4, 8, 16, 32 or 64 bits, the element repeated across the
//! register. Stored as `N:immr:imms`, which Arm's `DecodeBitMasks` reads: the element's size
//! and how many ones in `N` and `imms`, the rotation in `immr`.

/// `imms` and `immr` are 6 bits.
const FIELD_BITS: u32 = 6;
const FIELD_MASK: u32 = (1 << FIELD_BITS) - 1;
const WIDE: u32 = 64;
const NARROW: u32 = 32;
/// The smallest element.
const SMALLEST: u32 = 2;

fn width(wide: bool) -> u32 {
    if wide { WIDE } else { NARROW }
}

/// The low `size` bits set.
fn ones(size: u32) -> u64 {
    if size == WIDE { u64::MAX } else { (1 << size) - 1 }
}

fn rotate_right(element: u64, by: u32, size: u32) -> u64 {
    if by == 0 { element } else { (element >> by | element << (size - by)) & ones(size) }
}

fn repeat(element: u64, size: u32, width: u32) -> u64 {
    (0..width / size).fold(0, |value, index| value | element << (index * size))
}

/// The number `n`, `immr` and `imms` make in a register 64 bits wide or 32, or `None` if Arm
/// reserves them.
pub fn decode(n: u32, immr: u32, imms: u32, wide: bool) -> Option<u64> {
    let combined = n << FIELD_BITS | !imms & FIELD_MASK;
    // The element's size is 2 to the power of the highest bit set.
    let power = combined.checked_ilog2()?;
    let size = 1 << power;
    if power == 0 || size > width(wide) {
        return None;
    }
    let (count, rotation) = (imms & (size - 1), immr & (size - 1));
    // All ones in an element is reserved.
    if count == size - 1 {
        return None;
    }
    Some(repeat(rotate_right(ones(count + 1), rotation, size), size, width(wide)))
}

/// The `n`, `immr` and `imms` that make `value`, which fits the register, or `None` if no
/// pattern does.
pub fn encode(value: u64, wide: bool) -> Option<(u32, u32, u32)> {
    let width = width(wide);
    if value == 0 || value == ones(width) {
        return None;
    }
    let mut size = width;
    while size > SMALLEST && repeat(value & ones(size / 2), size / 2, width) == value {
        size /= 2;
    }
    let element = value & ones(size);
    let count = element.count_ones();
    let rotation = (0..size).find(|&by| rotate_right(ones(count), by, size) == element)?;
    // The size's high bits in `imms`, as ones above a zero, or in `n` for 64.
    let imms = (FIELD_MASK << (size.ilog2() + 1)) & FIELD_MASK | (count - 1);
    Some((u32::from(size == WIDE), rotation, imms))
}
