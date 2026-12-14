use super::*;

struct Fake {
    upload: Vec<u8>,
}

impl Memory for Fake {
    fn area(&mut self, area: Area) -> &mut [u8] {
        match area {
            Area::Upload => &mut self.upload,
        }
    }
}

fn memory(bytes: usize) -> Fake {
    Fake { upload: vec![0xEE; bytes] }
}

/// A file whose every chunk differs, so one in the wrong place shows.
fn file(size: usize) -> Vec<u8> {
    (0..size).map(|index| (index * 7 + index / CHUNK_BYTES) as u8).collect()
}

const SESSION: u32 = 0x5E55_1011;

fn started(receiver: &mut Receiver, memory: &mut Fake, contents: &[u8]) -> Status {
    let reply = receiver.receive(&start(SESSION, Area::Upload, contents.len() as u32, crc32(contents)), memory).expect("a start is answered");
    Status::parse(&reply).unwrap()
}

fn ask_status(receiver: &mut Receiver, memory: &mut Fake) -> Status {
    Status::parse(&receiver.receive(&ask(), memory).expect("an ask is answered")).unwrap()
}

fn send_chunk(receiver: &mut Receiver, memory: &mut Fake, contents: &[u8], number: u32) {
    let mut datagram = [0; CHUNK_HEADER_BYTES + CHUNK_BYTES];
    let length = chunk(SESSION, number, contents, &mut datagram);
    assert_eq!(receiver.receive(&datagram[..length], memory), None, "chunks aren't answered");
}

const WINDOW: usize = 128;

/// Runs a whole transfer, dropping each chunk for which `lose` says so, and returns how
/// many rounds it took.
fn transfer(contents: &[u8], memory: &mut Fake, mut lose: impl FnMut(u32) -> bool) -> u32 {
    let mut receiver = Receiver::new();
    let mut status = started(&mut receiver, memory, contents);
    let mut sender = Sender::new(contents.len() as u32);
    let mut rounds = 0;
    while status.state == State::Receiving {
        rounds += 1;
        assert!(rounds < 10_000, "no progress");
        let mut next = [0; WINDOW];
        let count = sender.next(&status, &mut next);
        for &number in &next[..count] {
            if !lose(number) {
                send_chunk(&mut receiver, memory, contents, number);
            }
        }
        status = ask_status(&mut receiver, memory);
    }
    assert_eq!(status.state, State::Complete);
    rounds
}

#[test]
fn a_file_arrives_whole() {
    let contents = file(100 * CHUNK_BYTES + 17);
    let mut memory = memory(1 << 20);
    let rounds = transfer(&contents, &mut memory, |_| false);
    assert_eq!(memory.upload[..contents.len()], contents);
    assert_eq!(memory.upload[contents.len()], 0xEE, "nothing past its end is touched");
    assert_eq!(rounds, 1, "101 chunks fit in one window");
}

#[test]
fn lost_chunks_are_sent_again_until_everything_arrives() {
    let contents = file(3000 * CHUNK_BYTES + 5);
    let mut memory = memory(8 << 20);
    // A fixed pseudo-random fifth of every send is lost.
    let mut seed: u32 = 12345;
    let rounds = transfer(&contents, &mut memory, |_| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed.is_multiple_of(5)
    });
    assert_eq!(memory.upload[..contents.len()], contents);
    assert!(rounds < 60, "{rounds} rounds");
}

#[test]
fn a_chunk_lost_again_and_again_holds_back_only_the_horizon() {
    let contents = file(1000 * CHUNK_BYTES);
    let mut memory = memory(2 << 20);
    let mut losses = 0;
    transfer(&contents, &mut memory, |number| {
        let lose = number == 3 && losses < 5;
        losses += u32::from(lose);
        lose
    });
    assert_eq!(memory.upload[..contents.len()], contents);
}

#[test]
fn the_sender_never_goes_past_the_horizon() {
    let mut sender = Sender::new(10_000 * CHUNK_BYTES as u32);
    let status = Status { session: SESSION, state: State::Receiving, first_missing: 0, arrived: [0; HORIZON_BYTES] };
    let mut next = [0; 1000];
    assert_eq!(sender.next(&status, &mut next), HORIZON as usize);
    assert_eq!(next[HORIZON as usize - 1], HORIZON - 1);
}

#[test]
fn the_sender_sends_what_was_lost_before_anything_new() {
    let mut sender = Sender::new(1000 * CHUNK_BYTES as u32);
    let first = Status { session: SESSION, state: State::Receiving, first_missing: 0, arrived: [0; HORIZON_BYTES] };
    let mut next = [0; 4];
    sender.next(&first, &mut next);
    assert_eq!(next, [0, 1, 2, 3]);
    // 0 and 2 arrived, 1 and 3 didn't.
    let mut arrived = [0; HORIZON_BYTES];
    arrived[0] = 0b0010;
    let later = Status { session: SESSION, state: State::Receiving, first_missing: 1, arrived };
    sender.next(&later, &mut next);
    assert_eq!(next, [1, 3, 4, 5]);
}

#[test]
fn a_wrong_checksum_is_reported_once_everything_arrives() {
    let contents = file(3 * CHUNK_BYTES);
    let mut memory = memory(1 << 20);
    let mut receiver = Receiver::new();
    let reply = receiver.receive(&start(SESSION, Area::Upload, contents.len() as u32, crc32(&contents) ^ 1), &mut memory).unwrap();
    assert_eq!(Status::parse(&reply).unwrap().state, State::Receiving);
    for number in 0..3 {
        send_chunk(&mut receiver, &mut memory, &contents, number);
    }
    assert_eq!(ask_status(&mut receiver, &mut memory).state, State::BadChecksum);
}

#[test]
fn a_start_that_doesnt_fit_is_refused() {
    let mut receiver = Receiver::new();
    let mut memory = memory(1000);
    let cases = [("bigger than the area", start(SESSION, Area::Upload, 1001, 0)), ("empty", start(SESSION, Area::Upload, 0, 0))];
    for (what, datagram) in cases {
        let status = Status::parse(&Receiver::new().receive(&datagram, &mut memory).unwrap()).unwrap();
        assert_eq!(status.state, State::Refused, "{what}");
    }
    let mut unknown = start(SESSION + 1, Area::Upload, 10, 0);
    unknown[5] = 9;
    assert_eq!(Status::parse(&receiver.receive(&unknown, &mut memory).unwrap()).unwrap().state, State::Refused, "an unknown area");
    let fits = start(SESSION + 2, Area::Upload, 1000, 0);
    assert_eq!(Status::parse(&receiver.receive(&fits, &mut memory).unwrap()).unwrap().state, State::Receiving, "exactly the area");
}

#[test]
fn a_repeated_start_keeps_what_arrived_and_a_new_session_starts_over() {
    let contents = file(3 * CHUNK_BYTES);
    let mut memory = memory(1 << 20);
    let mut receiver = Receiver::new();
    started(&mut receiver, &mut memory, &contents);
    send_chunk(&mut receiver, &mut memory, &contents, 0);
    assert_eq!(started(&mut receiver, &mut memory, &contents).first_missing, 1, "the same session again");
    let fresh = Status::parse(&receiver.receive(&start(SESSION + 1, Area::Upload, contents.len() as u32, 0), &mut memory).unwrap()).unwrap();
    assert_eq!((fresh.session, fresh.first_missing), (SESSION + 1, 0));
    assert_eq!(fresh.arrived, [0; HORIZON_BYTES], "nothing of the old session's counts");
}

#[test]
fn a_first_start_can_be_session_0() {
    let mut memory = memory(1000);
    let reply = Receiver::new().receive(&start(0, Area::Upload, 10, 0), &mut memory).unwrap();
    assert_eq!(Status::parse(&reply).unwrap().state, State::Receiving);
}

#[test]
fn chunks_that_dont_belong_are_ignored() {
    let contents = file(2 * CHUNK_BYTES + 10);
    let mut memory = memory(1 << 20);
    let mut receiver = Receiver::new();
    started(&mut receiver, &mut memory, &contents);
    let mut datagram = [0; CHUNK_HEADER_BYTES + CHUNK_BYTES];
    let length = chunk(SESSION + 1, 0, &contents, &mut datagram);
    receiver.receive(&datagram[..length], &mut memory);
    assert_eq!(ask_status(&mut receiver, &mut memory).first_missing, 0, "another session's");
    let length = chunk(SESSION, 0, &contents, &mut datagram);
    receiver.receive(&datagram[..length - 1], &mut memory);
    assert_eq!(ask_status(&mut receiver, &mut memory).first_missing, 0, "one too short");
    let length = chunk(SESSION, 2, &contents, &mut datagram);
    datagram[length] = 0;
    receiver.receive(&datagram[..length + 1], &mut memory);
    assert_eq!(ask_status(&mut receiver, &mut memory).arrived, [0; HORIZON_BYTES], "the last one too long");
    datagram[5] = 3;
    receiver.receive(&datagram[..length], &mut memory);
    let status = ask_status(&mut receiver, &mut memory);
    assert_eq!((status.first_missing, status.arrived), (0, [0; HORIZON_BYTES]), "past the end");
    assert_eq!(memory.upload[..2 * CHUNK_BYTES + 10], vec![0xEE; 2 * CHUNK_BYTES + 10][..], "nothing was written");
}

#[test]
fn nothing_but_a_start_or_an_ask_is_answered() {
    let mut memory = memory(1000);
    let mut receiver = Receiver::new();
    assert_eq!(receiver.receive(&[], &mut memory), None);
    assert_eq!(receiver.receive(&[ASK, 0], &mut memory), None);
    let short = start(SESSION, Area::Upload, 10, 0);
    assert_eq!(receiver.receive(&short[..short.len() - 1], &mut memory), None, "a start cut short");
    assert_eq!(receiver.receive(&[STATUS; STATUS_BYTES], &mut memory), None);
    assert_eq!(Status::parse(&receiver.receive(&ask(), &mut memory).unwrap()).unwrap().state, State::Idle);
}

#[test]
fn a_status_reports_chunks_past_the_first_missing_one() {
    let contents = file(10 * CHUNK_BYTES);
    let mut memory = memory(1 << 20);
    let mut receiver = Receiver::new();
    started(&mut receiver, &mut memory, &contents);
    for number in [0, 2, 9] {
        send_chunk(&mut receiver, &mut memory, &contents, number);
    }
    let status = ask_status(&mut receiver, &mut memory);
    assert_eq!(status.first_missing, 1);
    let has: Vec<u32> = (0..10).filter(|number| status.has(*number)).collect();
    assert_eq!(has, [0, 2, 9]);
    assert!(!status.has(status.first_missing + HORIZON), "nothing past the horizon is known");
}
