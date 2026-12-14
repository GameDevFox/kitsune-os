//! The editor on a level's program, the file `level-<name>.prg`: running it checks it, every
//! case one after another, a case a frame, and stepping steps through the first edge case.
//! Once a check's done, the level's scene takes it, for Aki's verdict.

use core::fmt::Write;

use den::Stopped;
use editor::programs::Name;
use editor::source::Source;
use editor::Editor;
use levels::{Case, Check, Level, Ran};

use super::run::Run;
use super::{put, Assembly, ACCENT, BAD, CELL_WIDTH, DIM, DIVIDER_X, LEFT, PANEL_LEFT, TEXT_COLOR, TITLE_ROW};
use crate::video::Framebuffer;
use crate::{board, den as runner, random};

/// Before the program's name, in the title.
const TITLE_PREFIX: &[u8] = b"Assembly editor: ";
/// Before a level's title, in its place, its goal on the right.
const LEVEL_PREFIX: &[u8] = b"Level: ";
/// After an example's name, until it's copied.
const EXAMPLE_NOTE: &[u8] = b", an example: changing it saves a copy";

/// Room for "rows 99/99", right of the level's title, by the divider.
const ROWS_COLUMNS: usize = 11;
/// Between it and the divider.
const ROWS_MARGIN: usize = 16;

/// How long a case may run before it's taken to never finish: around 150 million
/// instructions, far more than a level's answer needs, and short enough that every case of a
/// program that loops forever takes under 2 seconds. Stands in for the step limit until the
/// performance counter counts instructions run.
const CASE_MICROSECONDS: u32 = 100_000;

pub(super) struct LevelMode {
    pub(super) level: &'static Level,
    /// The check under way, and when its case started, if one's running.
    check: Option<(Check, Option<u32>)>,
    finished: Option<Check>,
}

/// How a case's run ended, for its check: being stopped is only ever its time running out.
fn ran(stopped: Stopped, registers: den::Registers) -> Ran {
    match stopped.why {
        den::Why::Asked => Ran::TooLong,
        _ if stopped.failed() => Ran::Crashed(stopped, registers),
        _ => Ran::Finished(registers),
    }
}

impl Assembly {
    /// The editor on the learner's program for `level`.
    pub fn show_level(framebuffer: &Framebuffer, level: &'static Level) -> Self {
        let name = Name::level(level.name).unwrap_or_else(|| Name::automatic(0));
        let mut assembly = Self::show(framebuffer, Source::file(name));
        // A level that starts from a program, as one with a helper written, opens on it until
        // there's one of the learner's own.
        if assembly.editor.words().is_empty() && !level.starting.is_empty() {
            assembly.editor = Editor::with_program(level.starting);
        }
        assembly.level = Some(LevelMode { level, check: None, finished: None });
        assembly.draw(framebuffer);
        assembly
    }

    /// The title: the program's name, or the level's, with its goal.
    pub(super) fn draw_title(&self, framebuffer: &Framebuffer) {
        if let Some(mode) = &self.level {
            put(framebuffer, LEFT, TITLE_ROW, LEVEL_PREFIX, ACCENT);
            put(framebuffer, LEFT + LEVEL_PREFIX.len() * CELL_WIDTH, TITLE_ROW, mode.level.title.as_bytes(), ACCENT);
            // `levels::GOAL_COLUMNS` keeps it on the screen.
            put(framebuffer, PANEL_LEFT, TITLE_ROW, mode.level.goal.as_bytes(), TEXT_COLOR);
            if let Some(most) = mode.level.most_rows {
                let rows = self.editor.words().len();
                let mut shown = editor::Text::<ROWS_COLUMNS>::new();
                let _ = write!(shown, "rows {rows}/{most}");
                let left = DIVIDER_X - ROWS_MARGIN - shown.as_bytes().len() * CELL_WIDTH;
                put(framebuffer, left, TITLE_ROW, shown.as_bytes(), if rows > most { BAD } else { DIM });
            }
            return;
        }
        let shown = self.source.shown();
        put(framebuffer, LEFT, TITLE_ROW, TITLE_PREFIX, ACCENT);
        put(framebuffer, LEFT + TITLE_PREFIX.len() * CELL_WIDTH, TITLE_ROW, shown, ACCENT);
        if self.source.is_example() {
            put(framebuffer, LEFT + (TITLE_PREFIX.len() + shown.len()) * CELL_WIDTH, TITLE_ROW, EXAMPLE_NOTE, DIM);
        }
    }

    /// A check that's finished, once, for the verdict.
    pub fn take_finished(&mut self) -> Option<Check> {
        self.level.as_mut()?.finished.take()
    }

    /// Starts stepping through a case, paused before its first instruction.
    pub fn step_through(&mut self, case: Case) {
        self.start_with(true, &case.inputs, case.bytes());
    }

    /// The case stepping uses: the level's first edge case.
    pub(super) fn stepping_case(&self) -> Option<Case> {
        self.level.as_ref()?.level.first_case()
    }

    /// Checks the program against every case, saving it first.
    pub(super) fn start_check(&mut self) {
        let Some(level) = self.level.as_ref().map(|mode| mode.level) else { return };
        if self.editor.words().is_empty() {
            return;
        }
        self.save();
        let check = Check::new(level, &mut random::Hardware::new()).with_rows(self.editor.words().len());
        if let Some(mode) = self.level.as_mut() {
            mode.check = Some((check, None));
        }
        self.run = Some(Run::Checking);
    }

    /// Stops a check part way, as B asks.
    pub(super) fn abandon_check(&mut self) {
        runner::stop();
        let _ = runner::take_stopped();
        if let Some(mode) = self.level.as_mut() {
            mode.check = None;
        }
        self.run = None;
    }

    /// Moves the check on: takes in how a case went, stops one that's run too long, and
    /// starts the next, or finishes.
    pub(super) fn drive_check(&mut self) {
        let words = self.editor.words();
        let Some(mode) = self.level.as_mut() else { return };
        let Some((check, since)) = mode.check.as_mut() else { return };
        if let Some(started) = *since {
            match runner::take_stopped() {
                Some((stopped, registers)) => {
                    check.record_with_devices(ran(stopped, registers), runner::data(), runner::gpio());
                    *since = None;
                }
                // It's recorded once it's stopped, next frame.
                None if board::microseconds().wrapping_sub(started) > CASE_MICROSECONDS => return runner::stop(),
                None => return,
            }
        }
        match check.next() {
            Some(inputs) => {
                let data = check.data();
                let bytes = data.as_ref().map_or(&[][..], |data| &data[..]);
                match check.schedule() {
                    Some(schedule) => runner::start_threads(words, &inputs, bytes, schedule),
                    None => runner::start(words, &inputs, bytes, false),
                }
                *since = Some(board::microseconds());
            }
            None => {
                mode.finished = mode.check.take().map(|(check, _)| check);
                self.run = None;
            }
        }
    }
}
