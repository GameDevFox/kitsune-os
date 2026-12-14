//! Checking a program against a level: its edge cases, then its random ones, every one run
//! even after a failure, so the pitfalls are judged over them all. The kernel runs each case
//! `next` gives and hands back how it went with `record`; once there are none left, `verdict`.

use den::gpio::Gpio;
use den::threads::{self, Schedule, SCHEDULES};
use den::{Registers, Stopped};

use crate::memory::CaseMemory;
use crate::pitfalls::{self, Pitfall, Results};
use crate::{Answer, Data, Inputs, Level, Random, DATA_BYTES};

/// The most cases a check holds, edge and random together.
pub const MOST_CASES: usize = 32;
const _: () = assert!(SCHEDULES <= MOST_CASES, "a check holds every schedule");

/// How a case's run went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ran {
    /// It got to its end, returned or called, with these registers.
    Finished(Registers),
    /// It did something it couldn't.
    Crashed(Stopped, Registers),
    /// It was still going when its time was up.
    TooLong,
}

/// One case and how it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaseResult {
    pub inputs: Inputs,
    pub expected: Answer,
    pub ran: Ran,
    /// Its bytes, for a level with memory.
    pub memory: Option<CaseMemory>,
    /// How its threads took turns, for a level with more than one.
    pub schedule: Option<Schedule>,
    /// What the GPIO ended as, for a level that drives it.
    pub gpio: Option<Gpio>,
}

impl CaseResult {
    /// What each compared register ended as, if it finished.
    pub fn got(&self, level: &Level) -> Option<Answer> {
        let Ran::Finished(registers) = self.ran else { return None };
        let mut got = [0; crate::MOST_COMPARED];
        for (slot, &register) in got.iter_mut().zip(level.compared) {
            *slot = registers.x[register];
        }
        Some(got)
    }

    /// What it started with, to step through it again.
    pub fn case(&self) -> crate::Case {
        crate::Case { inputs: self.inputs, data: self.memory.map(|memory| memory.started) }
    }

    pub fn passed(&self, level: &Level) -> bool {
        let compared = level.compared.len();
        self.got(level).is_some_and(|got| got[..compared] == self.expected[..compared]) && self.memory.is_none_or(|memory| memory.wrong() == 0) && self.hardware_passed(level)
    }

    /// Whether the hardware ended as `level` wants, for a level that drives it.
    pub fn hardware_passed(&self, level: &Level) -> bool {
        level.hardware.is_none_or(|hardware| self.gpio.is_some_and(|gpio| (hardware.passed)(&gpio)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Every case passed.
    Passed,
    /// The first case that failed, by its place, and the pitfall that explains the failures,
    /// if one does.
    Failed { shown: usize, pitfall: Option<&'static Pitfall> },
    /// The program had more rows than the level allows, so no case ran.
    TooManyRows { rows: usize, most: usize },
}

pub struct Check {
    level: &'static Level,
    cases: [Inputs; MOST_CASES],
    /// Each case's bytes, for a level with memory.
    data: [Data; MOST_CASES],
    count: usize,
    results: [Option<CaseResult>; MOST_CASES],
    /// Each case's schedule, for a level with threads.
    schedules: [Option<Schedule>; MOST_CASES],
    done: usize,
    /// The program's rows, if they're more than the level allows.
    too_many: Option<usize>,
}

impl Check {
    /// A check of `level`, its random cases drawn from `random` now.
    pub fn new(level: &'static Level, random: &mut dyn Random) -> Self {
        let mut cases = [[0; crate::INPUT_REGISTERS]; MOST_CASES];
        let edges = level.edge_cases.len().min(MOST_CASES);
        cases[..edges].copy_from_slice(&level.edge_cases[..edges]);
        let count = (edges + level.random_cases).min(MOST_CASES);
        let mut data = [[0; DATA_BYTES]; MOST_CASES];
        for place in edges..count {
            cases[place] = (level.inputs)(random);
            if let Some(memory) = level.memory {
                data[place] = (memory.random)(&cases[place], random);
            }
        }
        if let Some(memory) = level.memory {
            let given = memory.edge.len().min(edges);
            data[..given].copy_from_slice(&memory.edge[..given]);
        }
        let mut schedules = [None; MOST_CASES];
        let count = if level.threads > 1 { Self::every_schedule(level, &mut cases, &mut data, &mut schedules) } else { count };
        Self { level, cases, data, count, results: [None; MOST_CASES], schedules, done: 0, too_many: None }
    }

    /// For a level with threads: a case for each schedule, its inputs and bytes the level's
    /// edge cases' in turn. Returns how many there are.
    fn every_schedule(level: &Level, cases: &mut [Inputs; MOST_CASES], data: &mut [Data; MOST_CASES], schedules: &mut [Option<Schedule>; MOST_CASES]) -> usize {
        let count = SCHEDULES.min(MOST_CASES);
        let edges = level.edge_cases.len().max(1);
        for place in 0..count {
            cases[place] = level.edge_cases.get(place % edges).copied().unwrap_or_default();
            if let Some(memory) = level.memory.filter(|memory| !memory.edge.is_empty()) {
                data[place] = memory.edge[place % memory.edge.len()];
            }
            schedules[place] = Some(threads::schedule(place));
        }
        count
    }

    /// Measures a program of `rows` against the level's limit: over it, no case runs.
    pub fn with_rows(mut self, rows: usize) -> Self {
        if self.level.most_rows.is_some_and(|most| rows > most) {
            self.too_many = Some(rows);
            self.count = 0;
        }
        self
    }

    pub fn level(&self) -> &'static Level {
        self.level
    }

    /// The next case's inputs, if any are left to run.
    pub fn next(&self) -> Option<Inputs> {
        (self.done < self.count).then(|| self.cases[self.done])
    }

    /// The bytes to put at `DATA_ADDRESS` for the case `next` gives, for a level with memory.
    pub fn data(&self) -> Option<Data> {
        (self.level.memory.is_some() && self.done < self.count).then(|| self.data[self.done])
    }

    /// How the threads take turns in the case `next` gives, for a level with threads.
    pub fn schedule(&self) -> Option<Schedule> {
        self.schedules.get(self.done).copied().flatten().filter(|_| self.done < self.count)
    }

    /// How the case `next` gave went, for a level without memory.
    pub fn record(&mut self, ran: Ran) {
        let unchanged = self.data[self.done.min(MOST_CASES - 1)];
        self.record_with_data(ran, unchanged);
    }

    /// How the case `next` gave went, and what its bytes ended as.
    pub fn record_with_data(&mut self, ran: Ran, ended: Data) {
        self.record_with_devices(ran, ended, Gpio::new());
    }

    /// How the case `next` gave went, and what its bytes and the GPIO ended as.
    pub fn record_with_devices(&mut self, ran: Ran, ended: Data, gpio: Gpio) {
        if self.done < self.count {
            let inputs = self.cases[self.done];
            let started = self.data[self.done];
            let memory = self.level.memory.map(|memory| CaseMemory { started, wanted: memory.wanted.map(|wanted| wanted(&inputs, &started)), ended });
            let expected = match self.level.memory.and_then(|memory| memory.answer) {
                Some(answer) => answer(&inputs, &started),
                None => (self.level.answer)(&inputs),
            };
            let schedule = self.schedules[self.done];
            let gpio = self.level.hardware.map(|_| gpio);
            self.results[self.done] = Some(CaseResult { inputs, expected, ran, memory, schedule, gpio });
            self.done += 1;
        }
    }

    /// How many cases have run, and how many there are.
    pub fn progress(&self) -> (usize, usize) {
        (self.done, self.count)
    }

    pub fn result(&self, place: usize) -> Option<&CaseResult> {
        self.results.get(place)?.as_ref()
    }

    fn finished(&self) -> &[Option<CaseResult>] {
        &self.results[..self.done]
    }

    /// Every case's result so far, for a pitfall to say what it found.
    pub fn results(&self) -> Results<'_> {
        Results { level: self.level, cases: self.finished() }
    }

    /// Once every case has run: passed, or the first failure, and the level's own pitfall
    /// that explains them all, or else a shared one.
    pub fn verdict(&self) -> Option<Verdict> {
        if let (Some(rows), Some(most)) = (self.too_many, self.level.most_rows) {
            return Some(Verdict::TooManyRows { rows, most });
        }
        if self.done < self.count {
            return None;
        }
        let results = self.results();
        let Some(shown) = results.failures().next().map(|(place, _)| place) else { return Some(Verdict::Passed) };
        let pitfall = self.level.pitfalls.iter().chain(pitfalls::SHARED.iter()).find(|pitfall| (pitfall.applies)(&results));
        Some(Verdict::Failed { shown, pitfall })
    }
}
