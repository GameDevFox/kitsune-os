//! Running a learner's program in Den: in user mode, with only its own memory, sharing the
//! core with Kitsune, which carries on around it. The `den` crate says where everything is,
//! and why a program stopped; `arch/aarch64/user.rs` and `user.s` enter and leave user mode.
//!
//! Whoever wants a program run calls `start`. The main loop then gives it turns, with `poll`,
//! whenever it would otherwise be waiting, until it stops or `stop` is called. One started
//! paused gets no turns: `step` runs one instruction at a time, until `carry_on`.

use core::cell::UnsafeCell;
use core::ptr::addr_of;

use den::exclusive::{self, Outcome, Reservation};
use den::gpio::{self, Gpio, Led};
use den::threads::{self, Schedule, Turns, THREADS, THREAD_REGISTER};
use den::{Registers, Stopped, Why, MEMORY, MEMORY_BYTES, PROGRAM, PROGRAM_BYTES, WINDOW_END};

use crate::arch::{self, timer, Go, Trap, UserAccess, UserMemory};
use memview::{program_kind, Kind};

const WORD_BYTES: usize = 4;
pub const MOST_ROWS: usize = PROGRAM_BYTES / WORD_BYTES;
/// How long a turn lasts: serial input, read between turns, overflows after about 1.4 ms.
const TURNS_PER_SECOND: u64 = 2000;
/// Steps a threaded program takes in one turn, well inside the time a turn may last.
const STEPS_PER_TURN: usize = 200;
/// A step an interrupt beats to the core runs nothing, so it's tried again, this many times
/// at most: an interrupt keeps arriving only if something's badly wrong.
const STEP_TRIES: usize = 100;

/// A program's memory. Programs see it at the `den` crate's addresses.
#[repr(C, align(4096))]
struct Memory {
    program: [u32; MOST_ROWS],
    own: [u8; MEMORY_BYTES],
}

struct Running {
    registers: Registers,
    rows: usize,
    stopped: Option<Stopped>,
    /// Waiting for `step` or `carry_on`, rather than taking turns.
    paused: bool,
    /// The exclusive monitor, for the exclusive loads and stores a step carries out itself.
    reservation: Reservation,
    /// For a program run as threads, the second's registers, whose turn it is, and which
    /// have finished. `registers` are the first's.
    others: Option<Others>,
}

struct Others {
    registers: Registers,
    /// The second thread's exclusive monitor; `reservation` is the first's.
    reservation: Reservation,
    turns: Turns,
    finished: [bool; THREADS],
}

struct Shared<T>(UnsafeCell<T>);

// SAFETY: only the main loop uses these, on one core, and interrupt handlers never do.
unsafe impl<T> Sync for Shared<T> {}

static MEMORY_PAGES: Shared<Memory> = Shared(UnsafeCell::new(Memory { program: [0; MOST_ROWS], own: [0; MEMORY_BYTES] }));
static RUNNING: Shared<Option<Running>> = Shared(UnsafeCell::new(None));
/// The GPIO as the program sees it, virtual, as `den::gpio` says: the last program's, until
/// the next starts, for its check.
static GPIO: Shared<Gpio> = Shared(UnsafeCell::new(Gpio::new()));

fn running() -> &'static mut Option<Running> {
    // SAFETY: see `Shared`, and no caller keeps this across another call to it.
    unsafe { &mut *RUNNING.0.get() }
}

/// What the MMU should let user mode reach: everything else below `WINDOW_END` is left out.
pub fn user_memory() -> UserMemory<2> {
    let pages = MEMORY_PAGES.0.get();
    // SAFETY: only takes addresses.
    let (program, own) = unsafe { (addr_of!((*pages).program) as u64, addr_of!((*pages).own) as u64) };
    UserMemory {
        end: WINDOW_END,
        areas: [
            UserAccess { address: PROGRAM, physical: program, bytes: PROGRAM_BYTES as u64, code: true },
            UserAccess { address: MEMORY, physical: own, bytes: MEMORY_BYTES as u64, code: false },
        ],
    }
}

/// The program's view of its memory, for the memory viewer: its code from `PROGRAM`, then its
/// own memory from `MEMORY`, as `memview::program_kind` says. Read and written between its
/// turns, as everything here is.
pub struct ProgramMemory;

impl memview::Memory for ProgramMemory {
    fn kind(&self, address: u64) -> Kind {
        program_kind(address)
    }

    fn read(&self, address: u64) -> Option<u8> {
        // SAFETY: see `Shared`, and the program isn't running while the kernel is.
        let pages = unsafe { &*MEMORY_PAGES.0.get() };
        match program_kind(address) {
            Kind::ReadOnly => {
                let offset = (address - PROGRAM) as usize;
                Some(pages.program[offset / WORD_BYTES].to_le_bytes()[offset % WORD_BYTES])
            }
            Kind::Ram => Some(pages.own[(address - MEMORY) as usize]),
            Kind::Nothing => None,
        }
    }

    fn write(&mut self, address: u64, value: u8) -> bool {
        if program_kind(address) != Kind::Ram {
            return false;
        }
        // SAFETY: as in `read`.
        let pages = unsafe { &mut *MEMORY_PAGES.0.get() };
        pages.own[(address - MEMORY) as usize] = value;
        true
    }
}

/// Starts the program `words` is, in place of any other, with `inputs` in x0 up, as a
/// level's case gives them, and `paused` before its first instruction or not.
pub fn start(words: &[u32], inputs: &[u64], data: &[u8], paused: bool) {
    let rows = load(words, data);
    *running() = Some(Running { registers: starting(rows, inputs), rows, stopped: None, paused, reservation: None, others: None });
}

/// Starts the program `words` as two threads, each with `inputs` and its number in x1, and a
/// stack of its own, taking turns as `schedule` says. It runs a step at a time, so it can be
/// switched between any two instructions.
pub fn start_threads(words: &[u32], inputs: &[u64], data: &[u8], schedule: Schedule) {
    let rows = load(words, data);
    let thread = |number: usize| {
        let mut registers = starting(rows, inputs);
        registers.x[THREAD_REGISTER] = number as u64;
        registers.sp = threads::stack(number);
        registers
    };
    let others = Others { registers: thread(1), reservation: None, turns: Turns::new(schedule), finished: [false; THREADS] };
    *running() = Some(Running { registers: thread(0), rows, stopped: None, paused: false, reservation: None, others: Some(others) });
}

/// A program's registers as it starts, with `inputs` from x0.
fn starting(rows: usize, inputs: &[u64]) -> Registers {
    let mut registers = Registers::start(rows);
    let given = inputs.len().min(registers.x.len());
    registers.x[..given].copy_from_slice(&inputs[..given]);
    registers
}

/// Puts `words` and `data` in the program's memory, returning how many rows it has.
fn load(words: &[u32], data: &[u8]) -> usize {
    let rows = words.len().min(MOST_ROWS);
    // SAFETY: see `Shared`, and no program is running, as this is the kernel.
    let pages = unsafe { &mut *MEMORY_PAGES.0.get() };
    pages.program.fill(0);
    pages.program[..rows].copy_from_slice(&words[..rows]);
    pages.own.fill(0);
    let given = data.len().min(MEMORY_BYTES);
    pages.own[..given].copy_from_slice(&data[..given]);
    arch::publish_code(pages.program.as_ptr() as usize, PROGRAM_BYTES);
    // SAFETY: see `Shared`.
    unsafe { *GPIO.0.get() = Gpio::new() };
    crate::heartbeat::hold(None);
    rows
}

/// The GPIO as the last program left it.
pub fn gpio() -> Gpio {
    // SAFETY: see `Shared`; only read between the program's turns.
    unsafe { *GPIO.0.get() }
}

/// Carries out a load or store that trapped on the virtual GPIO, with `cause` and `address`
/// as the CPU gave them, passing the LED on to the real one. Whether it did, so the program
/// can go on, with `registers` past the instruction.
fn device(registers: &mut Registers, rows: usize, cause: u64, address: u64) -> bool {
    let row = ((registers.pc - PROGRAM) / WORD_BYTES as u64) as usize;
    if !den::device::data_abort(cause) || !registers.pc.is_multiple_of(WORD_BYTES as u64) || row >= rows {
        return false;
    }
    // SAFETY: see `Shared`, and the program isn't running while the kernel is.
    let (pages, state) = unsafe { (&*MEMORY_PAGES.0.get(), &mut *GPIO.0.get()) };
    match gpio::carry_out(state, pages.program[row], address, registers) {
        Some(Led::Lit(lit)) => {
            crate::heartbeat::hold(Some(lit));
            true
        }
        Some(Led::Unchanged) => true,
        None => false,
    }
}

/// The first bytes of the program's own memory, where a level's case put its data, as they
/// are now, after it's run.
pub fn data() -> levels::Data {
    // SAFETY: see `Shared`; only read between the program's turns.
    let pages = unsafe { &*MEMORY_PAGES.0.get() };
    let mut data = [0; levels::DATA_BYTES];
    data.copy_from_slice(&pages.own[..levels::DATA_BYTES]);
    data
}

/// Gives the program a turn, if one is running and not paused.
pub fn poll() {
    let Some(program) = running().as_mut().filter(|program| program.stopped.is_none() && !program.paused) else { return };
    if program.others.is_some() {
        return threads_turn(program);
    }
    if let Trap::Exception { cause, address } = arch::run_user(&mut program.registers, Go::For(timer::frequency() / TURNS_PER_SECOND)) {
        // One a device's goes on next turn, as an interrupt's would.
        if !device(&mut program.registers, program.rows, cause, address) {
            program.stopped = Some(Stopped::from_exception(cause, address, program.registers.pc, program.rows));
        }
    }
}

/// Gives a threaded program a turn: some steps, each by whichever thread's turn it is. A
/// thread that finishes waits for the other; one that can't go on stops them both.
fn threads_turn(program: &mut Running) {
    let Running { registers, rows, stopped, reservation, others: Some(others), .. } = program else { return };
    for _ in 0..STEPS_PER_TURN {
        let Some((thread, _)) = others.turns.next(others.finished) else {
            *stopped = Some(Stopped { why: Why::ReachedEnd, row: None });
            return;
        };
        let (thread_registers, own, other) = if thread == 0 { (&mut *registers, &mut *reservation, &mut others.reservation) } else { (&mut others.registers, &mut others.reservation, &mut *reservation) };
        // A write to what the other thread watches clears its monitor, as another core's does.
        let before = exclusive::watched(own_memory(), other);
        let result = step_once(thread_registers, *rows, own);
        if exclusive::watched(own_memory(), other) != before {
            *other = None;
        }
        match result {
            None => {}
            Some(ended) if matches!(ended.why, Why::ReachedEnd | Why::Call(_)) => others.finished[thread] = true,
            Some(failed) => {
                *stopped = Some(failed);
                return;
            }
        }
    }
}

/// The program's own memory, to read between its steps.
fn own_memory() -> &'static [u8] {
    // SAFETY: see `Shared`; only read between the program's turns, and not kept across them.
    unsafe { &(*MEMORY_PAGES.0.get()).own }
}

/// Runs the paused program's next instruction, which can stop it.
pub fn step() {
    let Some(program) = running().as_mut().filter(|program| program.stopped.is_none() && program.paused) else { return };
    program.stopped = step_once(&mut program.registers, program.rows, &mut program.reservation);
}

/// Runs the next instruction of a program of `rows` with `registers`, returning why it
/// stopped, if that did. Exclusive loads and stores are carried out here, with `reservation`
/// as the monitor, as a step clears the CPU's.
fn step_once(registers: &mut Registers, rows: usize, reservation: &mut Reservation) -> Option<Stopped> {
    // SAFETY: see `Shared`, and the program isn't running while the kernel is.
    let pages = unsafe { &mut *MEMORY_PAGES.0.get() };
    let row = ((registers.pc - PROGRAM) / WORD_BYTES as u64) as usize;
    if registers.pc.is_multiple_of(WORD_BYTES as u64) && row < rows {
        match exclusive::emulate(pages.program[row], registers, &mut pages.own, reservation) {
            Some(Outcome::Ran) if registers.pc == den::end(rows) => return Some(Stopped { why: Why::ReachedEnd, row: None }),
            Some(Outcome::Ran) => return None,
            Some(Outcome::Stopped(why)) => return Some(Stopped { why, row: Some(row) }),
            None => {}
        }
    }
    for _ in 0..STEP_TRIES {
        if let Trap::Exception { cause, address } = arch::run_user(registers, Go::Step) {
            if device(registers, rows, cause, address) {
                return (registers.pc == den::end(rows)).then_some(Stopped { why: Why::ReachedEnd, row: None });
            }
            return Stopped::after_step(cause, address, registers.pc, rows);
        }
    }
    println!("Den: a step was interrupted {STEP_TRIES} times running, so it's given up.");
    None
}

/// Lets the paused program take turns again, at full speed.
pub fn carry_on() {
    if let Some(program) = running().as_mut() {
        program.paused = false;
    }
}

/// The paused program's registers, if it's paused and hasn't stopped.
pub fn paused() -> Option<Registers> {
    running().as_ref().filter(|program| program.paused && program.stopped.is_none()).map(|program| program.registers)
}

/// Stops the program, if it's still running.
pub fn stop() {
    if let Some(program) = running().as_mut().filter(|program| program.stopped.is_none()) {
        program.stopped = Some(Stopped::asked(program.registers.pc, program.rows));
    }
}

/// Once the program has stopped, why, and its registers then. Only once.
pub fn take_stopped() -> Option<(Stopped, Registers)> {
    let program = running().take_if(|program| program.stopped.is_some())?;
    program.stopped.map(|stopped| (stopped, program.registers))
}
