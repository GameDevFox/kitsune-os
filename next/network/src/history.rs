//! The last `N` bytes written, such as the console's output, which several readers each
//! read at their own pace, by position: a reader that falls more than `N` behind skips what
//! was overwritten, rather than holding the writer up. A page that connects late sees the
//! recent past, as the PC server's hub does.

pub struct History<const N: usize> {
    bytes: [u8; N],
    /// Everything ever written, so a position names a byte for good.
    total: u64,
}

/// What a reader at some position hasn't read yet: `skipped` bytes lost to overwriting,
/// then the rest, in two pieces when it wraps around the end.
#[derive(Debug, PartialEq, Eq)]
pub struct Since<'a> {
    pub skipped: u64,
    pub first: &'a [u8],
    pub second: &'a [u8],
}

impl<const N: usize> Default for History<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> History<N> {
    pub const fn new() -> Self {
        Self { bytes: [0; N], total: 0 }
    }

    /// Where its bytes are, for looking at them in memory.
    pub fn as_ptr(&self) -> *const u8 {
        self.bytes.as_ptr()
    }

    /// Where a reader starting now begins.
    pub fn total(&self) -> u64 {
        self.total
    }

    pub fn write(&mut self, data: &[u8]) {
        // Only the last N bytes of a long write can be kept.
        let skipped = data.len().saturating_sub(N);
        self.total += skipped as u64;
        for &byte in &data[skipped..] {
            self.bytes[(self.total % N as u64) as usize] = byte;
            self.total += 1;
        }
    }

    /// What's been written since `position`.
    pub fn since(&self, position: u64) -> Since<'_> {
        let oldest = self.total.saturating_sub(N as u64);
        let start = position.clamp(oldest, self.total);
        let (from, length) = ((start % N as u64) as usize, (self.total - start) as usize);
        let first_length = length.min(N - from);
        Since { skipped: start - position.min(start), first: &self.bytes[from..from + first_length], second: &self.bytes[..length - first_length] }
    }
}
