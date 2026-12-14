//! World 9: programs as two threads, every schedule `den::threads` has, simulated a step at a
//! time by the same `Turns` the kernel follows. Each program is a list of steps, one per
//! instruction, that can jump.

use den::threads::{Turns, THREADS, THREAD_REGISTER};
use den::Registers;
use levels::{by_name, Check, Data, Ran, Seeded, Verdict, DATA_ADDRESS};

mod common;
use common::said;

/// What a step does next.
enum Next {
    On,
    To(usize),
}

/// One instruction's worth, on a thread's registers, the memory, and its exclusive monitor:
/// whether it holds one. A store by the other thread clears it, as in the kernel.
type Step = Box<dyn Fn(&mut Registers, &mut Data, &mut bool) -> Next>;

const MOST_STEPS: usize = 100_000;

fn at(place: usize) -> usize {
    place * 8
}

fn get(data: &Data, place: usize) -> u64 {
    u64::from_le_bytes(data[at(place)..at(place) + 8].try_into().unwrap())
}

fn put(data: &mut Data, place: usize, value: u64) {
    data[at(place)..at(place) + 8].copy_from_slice(&value.to_le_bytes());
}

/// Runs every case of `name` with `program` for each thread.
fn check(name: &str, program: impl Fn(u64) -> Vec<Step>) -> Check {
    let level = by_name(name).unwrap();
    let mut check = Check::new(level, &mut Seeded::new(1));
    let programs = [program(0), program(1)];
    while let Some(inputs) = check.next() {
        let mut data = check.data().unwrap();
        let mut turns = Turns::new(check.schedule().expect("a schedule"));
        let mut registers = [Registers::start(1); THREADS];
        let mut places = [0; THREADS];
        let mut held = [false; THREADS];
        for (thread, registers) in registers.iter_mut().enumerate() {
            registers.x[..inputs.len()].copy_from_slice(&inputs);
            registers.x[THREAD_REGISTER] = thread as u64;
        }
        let mut steps = 0;
        let ran = loop {
            let finished = [places[0] >= programs[0].len(), places[1] >= programs[1].len()];
            let Some((thread, _)) = turns.next(finished) else { break Ran::Finished(registers[0]) };
            let before = data;
            places[thread] = match programs[thread][places[thread]](&mut registers[thread], &mut data, &mut held[thread]) {
                Next::On => places[thread] + 1,
                Next::To(place) => place,
            };
            // Every reservation here is on the first word, the counter or the lock.
            if data[..8] != before[..8] {
                held[1 - thread] = false;
            }
            steps += 1;
            if steps > MOST_STEPS {
                break Ran::TooLong;
            }
        };
        check.record_with_data(ran, data);
    }
    check
}

fn step(change: impl Fn(&mut Registers, &mut Data) + 'static) -> Step {
    Box::new(move |registers, data, _| {
        change(registers, data);
        Next::On
    })
}

/// Load, add, store: three steps, so another thread can come between.
fn plain_add(times: usize) -> Vec<Step> {
    let mut steps = Vec::new();
    for _ in 0..times {
        steps.push(step(|r, data| r.x[9] = get(data, 0)));
        steps.push(step(|r, _| r.x[9] += 1));
        steps.push(step(|r, data| put(data, 0, r.x[9])));
    }
    steps
}

/// ldxr, add, stxr, and back if it didn't write, from `start`.
fn whole_add(start: usize) -> Vec<Step> {
    vec![
        Box::new(|r: &mut Registers, data: &mut Data, held: &mut bool| {
            r.x[9] = get(data, 0);
            *held = true;
            Next::On
        }),
        step(|r, _| r.x[9] += 1),
        Box::new(move |r: &mut Registers, data: &mut Data, held: &mut bool| {
            if !std::mem::take(held) {
                return Next::To(start);
            }
            put(data, 0, r.x[9]);
            Next::On
        }),
    ]
}

fn passes(failed: &Check) {
    assert_eq!(failed.verdict(), Some(Verdict::Passed), "{}", said(failed));
}

fn hints(failed: &Check, hint: &str) {
    assert!(said(failed).contains(hint), "wanting {hint:?}: {:?}", said(failed));
}

#[test]
fn every_schedule_is_tried_with_each_threads_number() {
    let check = check("together", |_| plain_add(1));
    let (_, count) = check.progress();
    assert_eq!(count, den::threads::SCHEDULES);
    assert!(check.result(0).unwrap().memory.is_some());
}

#[test]
fn a_plain_add_loses_one_and_a_whole_one_doesnt() {
    hints(&check("together", |_| plain_add(1)), "Gotcha");
    passes(&check("together", |_| whole_add(0)));
}

#[test]
fn counting_needs_each_add_whole() {
    hints(&check("count-together", |_| plain_add(3)), "Some adds were lost");
    passes(&check("count-together", |_| (0..3).flat_map(|time| whole_add(time * 3)).collect()));
}

#[test]
fn the_failure_says_how_the_threads_took_turns() {
    let failed = check("together", |_| plain_add(1));
    let Some(Verdict::Failed { shown, .. }) = failed.verdict() else { panic!("passed") };
    let mut text = String::new();
    levels::describe(failed.level(), failed.result(shown).unwrap(), &mut text).unwrap();
    assert!(text.starts_with("With x0 = 0x8000, and the threads taking turns an instruction at a time, I wanted"), "{text}");
}

// Take the lock: words are the lock, the two balances, and the total.

fn take_lock() -> Vec<Step> {
    vec![
        Box::new(|r: &mut Registers, data: &mut Data, held: &mut bool| {
            r.x[2] = get(data, 0);
            *held = true;
            Next::On
        }),
        Box::new(|r: &mut Registers, _: &mut Data, _: &mut bool| if r.x[2] != 0 { Next::To(0) } else { Next::On }),
        Box::new(|_: &mut Registers, data: &mut Data, held: &mut bool| {
            if !std::mem::take(held) {
                return Next::To(0);
            }
            put(data, 0, 1);
            Next::On
        }),
    ]
}

fn move_ten() -> Vec<Step> {
    vec![
        step(|r, data| r.x[9] = get(data, 1)),
        step(|r, data| put(data, 1, r.x[9] - 10)),
        step(|r, data| r.x[9] = get(data, 2)),
        step(|r, data| put(data, 2, r.x[9] + 10)),
    ]
}

fn add_up() -> Vec<Step> {
    vec![step(|r, data| r.x[9] = get(data, 1)), step(|r, data| r.x[10] = get(data, 2)), step(|r, data| put(data, 3, r.x[9] + r.x[10]))]
}

fn let_go() -> Step {
    step(|_, data| put(data, 0, 0))
}

fn locked(thread: u64, release: bool) -> Vec<Step> {
    let mut steps = take_lock();
    steps.extend(if thread == 0 { move_ten() } else { add_up() });
    if release {
        steps.push(let_go());
    }
    steps
}

#[test]
fn the_lock_passes_held_by_both_and_knows_half_done_and_never_let_go() {
    passes(&check("lock", |thread| locked(thread, true)));
    hints(&check("lock", |thread| if thread == 0 { move_ten() } else { add_up() }), "on its way");
    // Thread 1 never lets go: thread 0 waits forever when it goes second, and when it went
    // first, the lock's still taken at the end.
    hints(&check("lock", |thread| locked(thread, thread == 0)), "never came free");
}

// Wait for it: words are the flag, the number and the result.

fn produce() -> Vec<Step> {
    vec![step(|r, data| r.x[9] = 2 * get(data, 1)), step(|r, data| put(data, 2, r.x[9])), step(|_, data| put(data, 0, 1))]
}

fn consume(wait: bool) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    if wait {
        steps.push(Box::new(|r: &mut Registers, data: &mut Data, _: &mut bool| {
            r.x[9] = get(data, 0);
            Next::On
        }));
        steps.push(Box::new(|r: &mut Registers, _: &mut Data, _: &mut bool| if r.x[9] == 0 { Next::To(0) } else { Next::On }));
    }
    steps.extend([step(|r, data| r.x[10] = get(data, 2)), step(|r, data| put(data, 2, r.x[10] + 1))]);
    steps
}

#[test]
fn waiting_passes_and_not_waiting_is_too_soon() {
    passes(&check("wait", |thread| if thread == 0 { produce() } else { consume(true) }));
    hints(&check("wait", |thread| if thread == 0 { produce() } else { consume(false) }), "didn't wait");
}

#[test]
fn the_shared_memory_is_where_x0_says() {
    let check = check("together", |_| vec![step(|r, _| assert_eq!(r.x[0], DATA_ADDRESS))]);
    assert!(check.progress().0 > 0);
}

#[test]
fn the_cases_cycle_through_the_starting_numbers() {
    let check = check("together", |_| whole_add(0));
    let started: Vec<u64> = (0..3).map(|place| get(&check.result(place).unwrap().memory.unwrap().started, 0)).collect();
    assert_eq!(started, [40, 0xff, 0]);
}
