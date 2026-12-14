//! Hints for mistakes a check's results show. A pitfall decides from every case's result
//! whether it applies; most use `every_failure`, which a mistake only some inputs show still
//! passes, and a coincidence on one case doesn't. These are the ones every level shares,
//! tried after its own.

use core::fmt::{self, Write};

use protocol::{Eyes, Mouth};

use crate::check::{CaseResult, Ran};
use crate::Level;

/// What Aki says about a mistake, and when.
pub struct Pitfall {
    pub eyes: Eyes,
    pub mouth: Mouth,
    pub applies: fn(&Results) -> bool,
    pub says: fn(&Results, &mut dyn Write) -> fmt::Result,
}

// Pitfalls are statics, so one is the same pitfall only as itself.
impl PartialEq for Pitfall {
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self, other)
    }
}

impl Eq for Pitfall {}

impl fmt::Debug for Pitfall {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("Pitfall")
    }
}

/// A check's results, every case run so far, by place.
pub struct Results<'a> {
    pub level: &'a Level,
    pub cases: &'a [Option<CaseResult>],
}

impl Results<'_> {
    pub fn failures(&self) -> impl Iterator<Item = (usize, &CaseResult)> {
        self.cases.iter().enumerate().filter_map(|(place, case)| Some((place, case.as_ref()?))).filter(|(_, case)| !case.passed(self.level))
    }

    /// Whether there's a failure, and `test` is true of every one.
    pub fn every_failure(&self, test: impl Fn(&CaseResult) -> bool) -> bool {
        let mut failures = self.failures().peekable();
        failures.peek().is_some() && failures.all(|(_, case)| test(case))
    }

    /// The first failure, the one shown.
    pub fn first_failure(&self) -> Option<&CaseResult> {
        self.failures().next().map(|(_, case)| case)
    }

    /// The register, other than the first compared, that holds the first compared one's
    /// answer in every failure, where at least `ENOUGH_FAILURES` failed, or every case did if
    /// there were fewer, and an answer isn't 0, which so many registers hold that it would
    /// prove nothing.
    pub fn answer_elsewhere(&self) -> Option<usize> {
        let first = self.failures().find(|(_, case)| case.expected[0] != 0)?.1;
        let Ran::Finished(registers) = first.ran else { return None };
        if self.failures().count() < ENOUGH_FAILURES.min(self.cases.len()) {
            return None;
        }
        // An input can hold it in one case by chance, as x1 does in 0 + 7, so each register
        // that holds it there is tried against every failure. The compared one can't: the
        // case would have passed.
        let holds = |register: usize| move |case: &CaseResult| matches!(case.ran, Ran::Finished(registers) if registers.x[register] == case.expected[0]);
        (0..registers.x.len()).filter(|&register| registers.x[register] == first.expected[0]).find(|&register| self.every_failure(holds(register)))
    }
}

/// Failures it takes before the answer in another register is believed: one can be chance,
/// unless it's a level's only case, such as a constant to put in a register.
const ENOUGH_FAILURES: usize = 2;

fn too_long(results: &Results) -> bool {
    results.every_failure(|case| case.ran == Ran::TooLong)
}

fn crashed(results: &Results) -> bool {
    results.every_failure(|case| matches!(case.ran, Ran::Crashed(..)))
}

fn elsewhere(results: &Results) -> bool {
    results.answer_elsewhere().is_some()
}

/// Every failure's first compared register is one away from its answer.
fn off_by_one(results: &Results) -> bool {
    results.every_failure(|case| case.got(results.level).is_some_and(|got| got[0] == case.expected[0].wrapping_add(1) || got[0] == case.expected[0].wrapping_sub(1)))
}

/// Tried in this order: a program that never finishes or crashes has no answer to look at.
pub static SHARED: [Pitfall; 4] = [
    Pitfall {
        eyes: Eyes::Embarrassed,
        mouth: Mouth::Pout,
        applies: too_long,
        says: |_, out| out.write_str("It never finished! A loop that never stops, maybe? Check what ends it."),
    },
    Pitfall {
        eyes: Eyes::Embarrassed,
        mouth: Mouth::Open,
        applies: crashed,
        says: |_, out| out.write_str("Oops, it stopped partway. Let's step through and see where."),
    },
    Pitfall {
        eyes: Eyes::Happy,
        mouth: Mouth::Smile,
        applies: elsewhere,
        says: |results, out| {
            let register = results.answer_elsewhere().unwrap_or_default();
            let wanted = results.level.compared.first().copied().unwrap_or_default();
            write!(out, "You've got the answer, but it's in x{register}. I'm looking in x{wanted}!")
        },
    },
    Pitfall {
        eyes: Eyes::Sparkle,
        mouth: Mouth::Grin,
        applies: off_by_one,
        says: |_, out| out.write_str("So close! It's one away from the answer every time."),
    },
];
