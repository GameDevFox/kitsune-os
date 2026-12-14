//! Whose turn it is, for each kind of schedule.

use den::threads::{schedule, Kind, Schedule, Turns, MOST_STOPPED_AFTER, SCHEDULES, THREADS};

/// The threads that run, step by step, for threads `lengths` instructions long, and whether
/// each step was a switch.
fn run(schedule: Schedule, lengths: [usize; THREADS]) -> (Vec<usize>, Vec<bool>) {
    let mut turns = Turns::new(schedule);
    let mut done = [0; THREADS];
    let (mut order, mut switches) = (Vec::new(), Vec::new());
    while let Some((thread, switching)) = turns.next([done[0] >= lengths[0], done[1] >= lengths[1]]) {
        done[thread] += 1;
        order.push(thread);
        switches.push(switching);
        assert!(order.len() < 10_000, "never ends");
    }
    (order, switches)
}

#[test]
fn whole_runs_one_then_the_other_while_neither_waits() {
    assert_eq!(run(Schedule::whole(0), [3, 2]).0, [0, 0, 0, 1, 1]);
    assert_eq!(run(Schedule::whole(1), [3, 2]).0, [1, 1, 0, 0, 0]);
}

#[test]
fn turns_alternate_and_the_last_finishes_alone() {
    assert_eq!(run(Schedule::turns(1), [3, 2]).0, [0, 1, 0, 1, 0]);
    assert_eq!(run(Schedule::turns(2), [5, 2]).0, [0, 0, 1, 1, 0, 0, 0]);
}

#[test]
fn stopped_runs_the_other_after_so_many_then_goes_back() {
    assert_eq!(run(Schedule::stopped(0, 2), [4, 3]).0, [0, 0, 1, 1, 1, 0, 0]);
    assert_eq!(run(Schedule::stopped(1, 1), [2, 2]).0, [1, 0, 0, 1]);
}

#[test]
fn a_thread_waiting_on_the_other_still_lets_it_finish() {
    // Thread 1 spins far longer than a slice: thread 0 must get turns meanwhile.
    let (order, _) = run(Schedule::stopped(0, 1), [3, 2000]);
    let last_of_0 = order.iter().rposition(|&thread| thread == 0).unwrap();
    assert!(last_of_0 < 1000, "thread 0 finished at step {last_of_0}");
}

#[test]
fn a_switch_is_said_only_when_the_thread_changes() {
    let (order, switches) = run(Schedule::turns(1), [2, 2]);
    assert_eq!(switches, [false, true, true, true]);
    let (_, switches) = run(Schedule::whole(0), [2, 0]);
    assert_eq!(switches, [false, false], "nothing to switch to");
    assert_eq!(order.len(), 4);
}

#[test]
fn every_schedule_is_different_and_kinds_read_back() {
    let all: Vec<_> = (0..SCHEDULES).map(schedule).collect();
    for (place, one) in all.iter().enumerate() {
        assert!(!all[..place].contains(one), "{one:?} twice");
    }
    assert_eq!(all[0].kind(), Kind::Whole { first: 0 });
    assert_eq!(all[2].kind(), Kind::Turns { every: 1 });
    assert_eq!(all[SCHEDULES - 1].kind(), Kind::Stopped { thread: 1, after: MOST_STOPPED_AFTER });
}

#[test]
fn each_thread_has_a_stack_of_its_own_in_the_programs_memory() {
    use den::threads::{stack, STACK_BYTES};
    assert_eq!(stack(0), den::MEMORY_END);
    assert_eq!(stack(1), den::MEMORY_END - STACK_BYTES);
    assert!(stack(THREADS - 1) - STACK_BYTES >= den::MEMORY + levels_data_bytes(), "below the level's data");
}

/// The bytes a level puts at the start of the memory, which no stack may reach.
fn levels_data_bytes() -> u64 {
    32
}
