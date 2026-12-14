//! More than one thread of a program, taking turns on one core an instruction at a time, as
//! "Concurrency levels" in `docs/vision.md` plans: a race seldom shows in random runs, so a
//! check forces each interleaving that matters instead, as Microsoft's CHESS does. Most races
//! need only one thread stopped at the wrong place, so the schedules here are every place to
//! stop one thread in its first few instructions while the other runs, as well as each thread
//! whole and turns of a few instructions. This decides whose turn it is; the kernel's `den.rs`
//! runs the steps.

/// How many threads a program runs as: each gets its number in x1.
pub const THREADS: usize = 2;
/// The register a thread finds its number in.
pub const THREAD_REGISTER: usize = 1;
/// Each thread's stack is its own, below the one before's, from the top of the program's
/// memory down.
pub const STACK_BYTES: u64 = 0x1000;

/// Where thread `thread`'s stack pointer starts.
pub const fn stack(thread: usize) -> u64 {
    crate::MEMORY_END - thread as u64 * STACK_BYTES
}

/// After the first switch, each thread runs this long before the other has a turn, so a
/// thread waiting for a lock the other holds still lets it finish.
const SLICE: usize = 500;
/// The most instructions into a thread that one is stopped, to try every place up to there.
pub const MOST_STOPPED_AFTER: usize = 13;
/// Turns this many instructions long.
const TURNS: [usize; 3] = [1, 2, 3];

/// Who runs first, how long before the first switch, and how long each turn is after that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub first: usize,
    pub switch_after: usize,
    pub then_every: usize,
}

impl Schedule {
    /// Thread `first`, then the other, each as long as a slice lets it: whole, unless it
    /// waits for the other.
    pub const fn whole(first: usize) -> Self {
        Self { first, switch_after: SLICE, then_every: SLICE }
    }

    /// Turns `every` instructions long, thread 0 first.
    pub const fn turns(every: usize) -> Self {
        Self { first: 0, switch_after: every, then_every: every }
    }

    /// Thread `first` stopped after `after` instructions while the other runs.
    pub const fn stopped(first: usize, after: usize) -> Self {
        Self { first, switch_after: after, then_every: SLICE }
    }

    /// What it is, in words: whole, in turns, or stopped.
    pub fn kind(&self) -> Kind {
        match (self.switch_after, self.then_every) {
            (SLICE, SLICE) => Kind::Whole { first: self.first },
            (after, every) if after == every => Kind::Turns { every },
            (after, _) => Kind::Stopped { thread: self.first, after },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Whole { first: usize },
    Turns { every: usize },
    Stopped { thread: usize, after: usize },
}

/// Every schedule a check tries, simplest first, so the failure shown is the plainest.
pub const SCHEDULES: usize = THREADS + TURNS.len() + THREADS * MOST_STOPPED_AFTER;

pub fn schedule(place: usize) -> Schedule {
    let stopped = place.saturating_sub(THREADS + TURNS.len());
    match place {
        _ if place < THREADS => Schedule::whole(place),
        _ if place < THREADS + TURNS.len() => Schedule::turns(TURNS[place - THREADS]),
        _ => Schedule::stopped(stopped % THREADS, 1 + stopped / THREADS),
    }
}

/// Whose turn it is, step by step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turns {
    schedule: Schedule,
    current: usize,
    /// Steps since this thread's turn began.
    ran: usize,
    switched: bool,
}

impl Turns {
    pub const fn new(schedule: Schedule) -> Self {
        Self { schedule, current: schedule.first, ran: 0, switched: false }
    }

    /// The thread that runs the next instruction, given which have `finished`, or `None` once
    /// they all have, and whether that's a switch from the last.
    pub fn next(&mut self, finished: [bool; THREADS]) -> Option<(usize, bool)> {
        if finished.iter().all(|&done| done) {
            return None;
        }
        let limit = if self.switched { self.schedule.then_every } else { self.schedule.switch_after };
        let other = (self.current + 1) % THREADS;
        // Not all have finished, so when this one has, the other hasn't.
        let switching = finished[self.current] || (self.ran >= limit && !finished[other]);
        if switching {
            self.current = other;
            self.ran = 0;
            self.switched = true;
        }
        self.ran += 1;
        Some((self.current, switching))
    }
}
