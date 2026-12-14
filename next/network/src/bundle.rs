//! Files packed into one blob, as `scripts/make-assets.py` packs the Pi's page into a slot of
//! the image region, so the kernel can serve them without a filesystem. Little-endian:
//!
//! ```text
//! 8 bytes   the magic bytes below
//! 4 bytes   number of files
//! per file  2 bytes path length, the path in UTF-8 starting with "/",
//!           4 bytes offset from the bundle's start, 4 bytes length
//! then      the files' contents
//! ```

pub const MAGIC: &[u8; 8] = b"KITFILES";
const COUNT_BYTES: usize = 4;
const PATH_LENGTH_BYTES: usize = 2;
const WORD_BYTES: usize = 4;

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(usize::from(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?)))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(bytes.get(at..at + WORD_BYTES)?.try_into().ok()?) as usize)
}

/// The contents of the file at `path`, or `None` if there's none, or the bundle is malformed
/// anywhere before it.
pub fn find<'a>(bundle: &'a [u8], path: &str) -> Option<&'a [u8]> {
    if bundle.get(..MAGIC.len())? != MAGIC {
        return None;
    }
    let count = u32_at(bundle, MAGIC.len())?;
    let mut at = MAGIC.len() + COUNT_BYTES;
    for _ in 0..count {
        let length = u16_at(bundle, at)?;
        let name = bundle.get(at + PATH_LENGTH_BYTES..at + PATH_LENGTH_BYTES + length)?;
        at += PATH_LENGTH_BYTES + length;
        let (offset, size) = (u32_at(bundle, at)?, u32_at(bundle, at + WORD_BYTES)?);
        at += 2 * WORD_BYTES;
        if name == path.as_bytes() {
            return bundle.get(offset..offset.checked_add(size)?);
        }
    }
    None
}
