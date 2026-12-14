//! Which levels the learner has passed, or said they already know, kept in TaigaFS as the
//! file `progress`: a line a level, its permanent name, a space, then `passed` or `known`.
//! Text, so it can be read off the card, and by name, so reordering levels loses nothing.
//! A level it doesn't name is new; a line naming no level is dropped.

use crate::LEVELS;

pub const FILE: &[u8] = b"progress";
/// Room for every level's line.
pub const MOST_BYTES: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    New,
    /// The learner said they already know it, so it needn't be done.
    Known,
    Passed,
}

const KNOWN: &[u8] = b"known";
const PASSED: &[u8] = b"passed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// By place in `LEVELS`.
    statuses: [Status; LEVELS.len()],
}

impl Default for Progress {
    fn default() -> Self {
        Self { statuses: [Status::New; LEVELS.len()] }
    }
}

impl Progress {
    pub fn read(file: &[u8]) -> Self {
        let mut progress = Self::default();
        for line in file.split(|&byte| byte == b'\n') {
            let mut words = line.split(|&byte| byte == b' ');
            let (Some(name), Some(status)) = (words.next(), words.next()) else { continue };
            let Some(place) = LEVELS.iter().position(|level| level.name().as_bytes() == name) else { continue };
            progress.statuses[place] = match status {
                KNOWN => Status::Known,
                PASSED => Status::Passed,
                _ => continue,
            };
        }
        progress
    }

    /// Writes it into `out`, returning how much it took. A level is left out if there's no
    /// room, which `MOST_BYTES` is large enough to never need.
    pub fn write(&self, out: &mut [u8]) -> usize {
        let mut length = 0;
        for (level, status) in LEVELS.iter().zip(self.statuses) {
            let word = match status {
                Status::New => continue,
                Status::Known => KNOWN,
                Status::Passed => PASSED,
            };
            let line = [level.name().as_bytes(), b" ", word, b"\n"];
            let size: usize = line.iter().map(|piece| piece.len()).sum();
            let Some(room) = out.get_mut(length..length + size) else { continue };
            let mut at = 0;
            for piece in line {
                room[at..at + piece.len()].copy_from_slice(piece);
                at += piece.len();
            }
            length += size;
        }
        length
    }

    pub fn status(&self, place: usize) -> Status {
        self.statuses.get(place).copied().unwrap_or(Status::New)
    }

    pub fn set(&mut self, place: usize, status: Status) {
        if let Some(slot) = self.statuses.get_mut(place) {
            *slot = status;
        }
    }
}
