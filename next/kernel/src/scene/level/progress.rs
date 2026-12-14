//! The learner's progress, read from the card the first time it's wanted, and saved there
//! each time a level's passed.

use core::cell::UnsafeCell;

use levels::progress::{Progress, Status, FILE, MOST_BYTES};

use crate::taiga;

struct Kept(UnsafeCell<Option<Progress>>);

// SAFETY: only the main loop uses this, on one core, and interrupt handlers never do.
unsafe impl Sync for Kept {}

static KEPT: Kept = Kept(UnsafeCell::new(None));

fn progress() -> &'static mut Progress {
    // SAFETY: see `Kept`, and no caller keeps this across another call to it.
    let kept = unsafe { &mut *KEPT.0.get() };
    kept.get_or_insert_with(|| {
        let mut file = [0; MOST_BYTES];
        taiga::read(FILE, &mut file).map_or_else(Progress::default, |length| Progress::read(&file[..length]))
    })
}

/// How far the learner has got with the level or lesson at `place` in `levels::LEVELS`.
pub fn status(place: usize) -> Status {
    progress().status(place)
}

/// Marks the level at `place` passed, over "known", and saves that.
pub fn pass(place: usize) {
    let progress = progress();
    if progress.status(place) == Status::Passed {
        return;
    }
    progress.set(place, Status::Passed);
    let mut file = [0; MOST_BYTES];
    let length = progress.write(&mut file);
    if let Err(error) = taiga::save(FILE, &file[..length]) {
        println!("Levels: couldn't save progress: {error:?}");
    }
}
