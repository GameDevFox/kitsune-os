//! Running the program from the editor, in Den, and the panel that shows how it went: why it
//! stopped, then every register, with those that changed standing out. Or stepping through
//! it, an instruction at a time, the row about to run selected, and the registers the last
//! step changed standing out.

use core::fmt::Write;

use den::{Registers, Stopped, GENERAL_REGISTERS, PROGRAM};
use editor::{Mode, Text};
use text_layout::wrap::wrap;

use super::{put, row_top, Assembly, ACCENT, BAD, CELL_WIDTH, DIM, FIRST_PROGRAM_ROW, PANEL_LEFT, TEXT_COLOR};
use crate::den as runner;
use crate::input::Action;
use crate::video::Framebuffer;

const REASON_ROW: usize = FIRST_PROGRAM_ROW + 1;
const REASON_COLUMNS: usize = 57;
const REASON_ROWS: usize = 2;
const REGISTERS_ROW: usize = 7;
/// Registers go down two columns, x0 to x15, then the rest and the stack pointer.
const REGISTERS_PER_COLUMN: usize = 16;
const COLUMN_WIDTH: usize = 29 * CELL_WIDTH;
const VALUE_LEFT: usize = 4 * CELL_WIDTH;
const FLAGS_ROW: usize = REGISTERS_ROW + REGISTERS_PER_COLUMN + 1;
const FLAGS_LEFT: usize = PANEL_LEFT + 7 * CELL_WIDTH;
const FLAG_STEP: usize = 4 * CELL_WIDTH;
const KEY_ROW: usize = FLAGS_ROW + 2;
const INSTRUCTION_BYTES: u64 = 4;

/// There's only ever one, so the size of how it went wastes nothing that boxing it would save.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Run {
    Going,
    /// Checking it against a level's cases, one after another.
    Checking,
    /// Waiting to run its next instruction, with its registers now and before the last step.
    Paused { registers: Registers, before: Registers, rows: usize },
    /// How it went, for a program that was this many rows and started with `start`.
    Over { stopped: Stopped, registers: Registers, start: Registers, rows: usize },
}

impl Assembly {
    /// Runs the program, saving it first, `paused` before its first instruction or not. In
    /// a level, running checks it, and stepping steps through its first edge case.
    pub(super) fn start(&mut self, paused: bool) {
        if self.level.is_some() && !paused {
            return self.start_check();
        }
        let case = self.stepping_case().unwrap_or(levels::Case { inputs: Default::default(), data: None });
        self.start_with(paused, &case.inputs, case.bytes());
    }

    /// The same, with `inputs` in x0 up, and `data` at the start of its memory.
    pub(super) fn start_with(&mut self, paused: bool, inputs: &[u64], data: &[u8]) {
        if self.editor.words().is_empty() {
            return;
        }
        self.save();
        // Out of whatever was being edited, which stays as it is.
        self.editor.go_to(self.editor.selected());
        runner::start(self.editor.words(), inputs, data, paused);
        let rows = self.editor.words().len();
        let mut registers = Registers::start(rows);
        registers.x[..inputs.len()].copy_from_slice(inputs);
        self.started_with = registers;
        self.run = Some(if paused { Run::Paused { registers, before: registers, rows } } else { Run::Going });
        self.show_next_row();
    }

    /// Selects the row a paused program is about to run, if it's one of them.
    fn show_next_row(&mut self) {
        if let Some(Run::Paused { registers, rows, .. }) = self.run {
            let row = (registers.pc.wrapping_sub(PROGRAM) / INSTRUCTION_BYTES) as usize;
            if row < rows {
                self.editor.go_to(row);
            }
        }
    }

    /// Runs the paused program's next instruction, and shows where that got it.
    fn step(&mut self) {
        let Some(Run::Paused { registers: before, rows, .. }) = self.run else { return };
        runner::step();
        match runner::paused() {
            Some(registers) => {
                self.run = Some(Run::Paused { registers, before, rows });
                self.show_next_row();
            }
            // It stopped, which `catch_up_run` shows.
            None => self.run = Some(Run::Going),
        }
    }

    /// Does what `action` does about running, returning whether that's all it does.
    pub(super) fn run_act(&mut self, action: Action) -> bool {
        match (self.run, action) {
            (Some(Run::Checking), Action::Back) => self.abandon_check(),
            (Some(Run::Checking), _) => {}
            (Some(Run::Going), Action::Back) => runner::stop(),
            // The program on the screen stays the one that's running.
            (Some(Run::Going), _) => {}
            (Some(Run::Paused { .. }), Action::Confirm) => self.step(),
            (Some(Run::Paused { .. }), Action::Run) => {
                runner::carry_on();
                self.run = Some(Run::Going);
            }
            (Some(Run::Paused { .. }), Action::Back) => {
                runner::stop();
                self.run = Some(Run::Going);
            }
            (Some(Run::Paused { .. }), _) => {}
            (_, Action::Run) => self.start(false),
            (Some(Run::Over { .. }), Action::Back) => self.run = None,
            _ => return false,
        }
        true
    }

    /// Catches up with the program: shows how it went once it stops, on the row it stopped at,
    /// and puts that away once the program's edited.
    pub(super) fn catch_up_run(&mut self) {
        match self.run {
            Some(Run::Going) => {
                let Some((stopped, registers)) = runner::take_stopped() else { return };
                if let Some(row) = stopped.row {
                    self.editor.go_to(row);
                }
                self.run = Some(Run::Over { stopped, registers, start: self.started_with, rows: self.editor.words().len() });
            }
            Some(Run::Checking) => self.drive_check(),
            Some(Run::Over { rows, .. }) if self.editor.mode() != Mode::Program || self.editor.words().len() != rows => self.run = None,
            _ => {}
        }
    }
}

pub fn draw(framebuffer: &Framebuffer, run: Run) {
    let (stopped, registers, start) = match run {
        Run::Going => return put(framebuffer, PANEL_LEFT, FIRST_PROGRAM_ROW, b"Running", ACCENT),
        Run::Checking => return put(framebuffer, PANEL_LEFT, FIRST_PROGRAM_ROW, b"Checking...", ACCENT),
        Run::Paused { registers, before, rows } => return draw_paused(framebuffer, registers, before, rows),
        Run::Over { stopped, registers, start, .. } => (stopped, registers, start),
    };
    put(framebuffer, PANEL_LEFT, FIRST_PROGRAM_ROW, stopped.heading().as_bytes(), if stopped.failed() { BAD } else { ACCENT });
    let mut reason = Text::<{ REASON_COLUMNS * REASON_ROWS }>::new();
    let _ = stopped.explain(&mut reason);
    for (line, text) in wrap(reason.as_bytes(), REASON_COLUMNS).take(REASON_ROWS).enumerate() {
        put(framebuffer, PANEL_LEFT, REASON_ROW + line, text, TEXT_COLOR);
    }

    draw_registers(framebuffer, registers, start, b"changed by the program");
}

fn draw_paused(framebuffer: &Framebuffer, registers: Registers, before: Registers, rows: usize) {
    put(framebuffer, PANEL_LEFT, FIRST_PROGRAM_ROW, b"Paused", ACCENT);
    let mut next = Text::<{ REASON_COLUMNS }>::new();
    let row = (registers.pc.wrapping_sub(PROGRAM) / INSTRUCTION_BYTES) as usize;
    let _ = if row < rows { write!(next, "It's about to run {:04x}.", registers.pc) } else { write!(next, "It's about to go to {:#x}.", registers.pc) };
    put(framebuffer, PANEL_LEFT, REASON_ROW, next.as_bytes(), TEXT_COLOR);
    draw_registers(framebuffer, registers, before, b"changed by the last step");
}

/// Every register and the flags, those that differ from `before` standing out, as `key` says.
fn draw_registers(framebuffer: &Framebuffer, registers: Registers, start: Registers, key: &[u8]) {
    let values = registers.x.into_iter().chain([registers.sp]);
    let before = start.x.into_iter().chain([start.sp]);
    for (index, (value, before)) in values.zip(before).enumerate() {
        let left = PANEL_LEFT + index / REGISTERS_PER_COLUMN * COLUMN_WIDTH;
        let row = REGISTERS_ROW + index % REGISTERS_PER_COLUMN;
        let color = if value == before { DIM } else { ACCENT };
        let mut name = Text::<4>::new();
        let _ = if index < GENERAL_REGISTERS { write!(name, "x{index}") } else { name.write_str("sp") };
        put(framebuffer, left, row, name.as_bytes(), color);
        let mut text = Text::<20>::new();
        let _ = write!(text, "{value:#x}");
        put(framebuffer, left + VALUE_LEFT, row, text.as_bytes(), color);
    }

    put(framebuffer, PANEL_LEFT, FLAGS_ROW, b"flags", DIM);
    for (index, (letter, set)) in registers.flags().into_iter().enumerate() {
        put(framebuffer, FLAGS_LEFT + index * FLAG_STEP, FLAGS_ROW, &[letter, if set { b'1' } else { b'0' }], if set { ACCENT } else { DIM });
    }
    framebuffer.fill_rect(PANEL_LEFT, row_top(KEY_ROW) + CELL_WIDTH / 2, CELL_WIDTH, CELL_WIDTH, ACCENT);
    put(framebuffer, PANEL_LEFT + 2 * CELL_WIDTH, KEY_ROW, key, DIM);
}
