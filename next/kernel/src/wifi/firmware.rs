//! The chip's firmware and settings, from the card, into its RAM, then started: the second
//! step of Wi-Fi in `NEXT.md`. The files are Raspberry Pi's, from `firmware-nonfree`, put on
//! the card under these names, as they can't be in this repo. The firmware is streamed in
//! pieces straight from the card's blocks, as a Taiga file is in one run.

use broadcom::firmware::{self, Chip, Ram};
use broadcom::{clock, settings};

use crate::board::sdio::Controller;
use crate::{board, taiga};

const FIRMWARE: &[u8] = b"wifi-firmware.bin";
const SETTINGS: &[u8] = b"wifi-settings.txt";
/// The firmware goes in this much at a time: 8 card blocks.
const PIECE_BYTES: usize = 8 * board::BLOCK_BYTES;
/// Room for the settings, which are about 2 KB, and them condensed.
const MOST_SETTINGS_BYTES: usize = 8 * 1024;
const WORD_BYTES: usize = 4;

pub enum Failure {
    /// The card has no file of this name, or it's too big.
    NoFile(&'static str),
    /// Reading the card failed, at this block.
    Card(u32),
    Chip(broadcom::Error),
}

impl core::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Self::NoFile(name) => write!(formatter, "no {name} on the card, or it's too big"),
            Self::Card(block) => write!(formatter, "reading the card failed at block {block}"),
            Self::Chip(error) => write!(formatter, "the chip said {error:?}"),
        }
    }
}

impl From<broadcom::Error> for Failure {
    fn from(error: broadcom::Error) -> Self {
        Self::Chip(error)
    }
}

impl From<sdio::Error> for Failure {
    fn from(error: sdio::Error) -> Self {
        Self::Chip(error.into())
    }
}

/// The firmware going into the chip's RAM, a piece at a time, so it can go in a few pieces
/// each pass of the main loop, and not hold everything up for half a second.
pub struct Loader {
    card_block: u32,
    length: usize,
    ram: Ram,
    offset: usize,
    reset_vector: [u8; WORD_BYTES],
}

impl Loader {
    /// Readies `chip` for the firmware, which must be on the card.
    pub fn new(controller: &mut Controller, chip: &Chip) -> Result<Self, Failure> {
        let found = taiga::find(FIRMWARE).ok_or(Failure::NoFile("wifi-firmware.bin"))?;
        let ram = firmware::prepare(controller, chip)?;
        Ok(Self { card_block: found.card_block, length: found.length, ram, offset: 0, reset_vector: [0; WORD_BYTES] })
    }

    /// Writes the next piece, returning whether that was the last.
    pub fn next(&mut self, controller: &mut Controller) -> Result<bool, Failure> {
        let mut piece = [0; PIECE_BYTES];
        let mut scratch = [0; PIECE_BYTES];
        let block = self.card_block + (self.offset / board::BLOCK_BYTES) as u32;
        board::read_blocks(block, &mut piece).map_err(|_| Failure::Card(block))?;
        let size = (self.length - self.offset).min(PIECE_BYTES);
        // The last piece is padded with zeros to a whole word, as the chip writes words.
        piece[size..].fill(0);
        let padded = size.next_multiple_of(WORD_BYTES);
        if self.offset == 0 {
            self.reset_vector.copy_from_slice(&piece[..WORD_BYTES]);
        }
        firmware::write_piece(controller, &self.ram, self.offset, &piece[..padded], &mut scratch)?;
        self.offset += size;
        Ok(self.offset >= self.length)
    }

    /// Once every piece is in, puts the settings in, releases the ARM to run the firmware,
    /// and asks for the fast clock that the firmware turns on, which `clock::fast_ready`
    /// then says has come. Returns how many bytes of firmware went in, and the RAM's size.
    pub fn release(&self, controller: &mut Controller, chip: &Chip) -> Result<(usize, u32), Failure> {
        let mut text = [0; MOST_SETTINGS_BYTES];
        let length = taiga::read(SETTINGS, &mut text).ok_or(Failure::NoFile("wifi-settings.txt"))?;
        let mut condensed = [0; MOST_SETTINGS_BYTES];
        let condensed_length = settings::condense(&text[..length], &mut condensed).ok_or(Failure::NoFile("wifi-settings.txt"))?;
        let mut scratch = [0; MOST_SETTINGS_BYTES];
        firmware::finish(controller, chip, &self.ram, &condensed[..condensed_length], self.reset_vector, &mut scratch)?;
        clock::request_fast(controller)?;
        Ok((self.length, self.ram.bytes))
    }
}
