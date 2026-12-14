//! A request through a scripted bus: its frame sent, an event that comes before its answer
//! kept for later, then the answer.

#[path = "../../sdio/tests/common/mod.rs"]
mod common;

use broadcom::control::{encode, GET_VARIABLE};
use broadcom::data;
use broadcom::link::Link;
use common::{Moved, Script, Step};
use sdio::extended::{argument, chunk};

/// A CMD53 to function 2's FIFO, moving `bytes`.
fn packets(write: bool, bytes: Vec<u8>) -> Step {
    let piece = chunk(bytes.len(), 512);
    Step { index: 53, argument: argument(2, 0, write, piece, false), answer: Ok(0x1000), data: Some(Moved { block_bytes: bytes.len(), bytes, blocks: 1 }) }
}

/// A frame read in two, its header then the rest, padded to whole words.
fn frame_read(channel: u8, payload: &[u8]) -> [Step; 2] {
    frame_read_in(channel, payload, 0)
}

/// The same, with the firmware's window at `window`.
fn frame_read_in(channel: u8, payload: &[u8], window: u8) -> [Step; 2] {
    let length = 12 + payload.len();
    let mut header = vec![0; 12];
    header[..2].copy_from_slice(&(length as u16).to_le_bytes());
    header[2..4].copy_from_slice(&(!(length as u16)).to_le_bytes());
    header[5] = channel;
    header[7] = 12;
    header[9] = window;
    let mut rest = payload.to_vec();
    rest.resize(payload.len().next_multiple_of(4), 0);
    [packets(false, header), packets(false, rest)]
}

/// An event's payload: a BDC header, the Ethernet and Broadcom ones, then the event.
fn event(kind: u32, status: u32) -> Vec<u8> {
    let mut payload = vec![0; 4 + 24 + 48];
    payload[28 + 4..28 + 8].copy_from_slice(&kind.to_be_bytes());
    payload[28 + 8..28 + 12].copy_from_slice(&status.to_be_bytes());
    payload
}

#[test]
fn an_event_before_the_answer_is_kept_for_later() {
    let mut sent = [0; 64];
    let length = encode(&mut sent, 0, 1, GET_VARIABLE, false, b"ver\0", 8).unwrap();
    let mut answer = vec![0; 16];
    answer[10] = 1;
    answer.extend(b"version!");
    let mut steps = vec![packets(true, sent[..length].to_vec())];
    steps.extend(frame_read(1, &event(46, 6)));
    steps.extend(frame_read(0, &answer));
    let mut bus = Script::of(steps);
    let mut link = Link::new(0x1800_4000);
    let mut reply = [0; 8];
    assert_eq!(link.request(&mut bus, GET_VARIABLE, false, b"ver\0", &mut reply), Ok(8));
    assert_eq!(&reply, b"version!");
    let kept = link.next_event(&mut bus, 0).unwrap().map(|event| (event.kind, event.status));
    assert_eq!(kept, Some((46, 6)), "the event, from before the answer");
    assert!(bus.steps.is_empty(), "and nothing read again for it");
}

#[test]
fn events_past_the_kept_ones_are_dropped() {
    let mut sent = [0; 64];
    let length = encode(&mut sent, 0, 1, GET_VARIABLE, false, b"ver\0", 8).unwrap();
    let mut answer = vec![0; 16];
    answer[10] = 1;
    answer.extend(b"version!");
    let mut steps = vec![packets(true, sent[..length].to_vec())];
    for kind in 0..5 {
        steps.extend(frame_read(1, &event(kind, 0)));
    }
    steps.extend(frame_read(0, &answer));
    let mut bus = Script::of(steps);
    let mut link = Link::new(0x1800_4000);
    assert_eq!(link.request(&mut bus, GET_VARIABLE, false, b"ver\0", &mut [0; 8]), Ok(8));
    let kinds: Vec<u32> = (0..4).map(|_| link.next_event(&mut bus, 0).unwrap().unwrap().kind).collect();
    assert_eq!(kinds, [0, 1, 2, 3], "the first four, oldest first");
    assert!(bus.steps.is_empty());
}

#[test]
fn frames_received_skip_events_which_are_kept() {
    let mut steps: Vec<Step> = frame_read(1, &event(16, 0)).into();
    // A data frame: a BDC header, then the Ethernet frame.
    steps.extend(frame_read_in(2, &[0x20, 0, 0, 0, 1, 2, 3, 4, 5, 6], 3));
    let mut bus = Script::of(steps);
    let mut link = Link::new(0x1800_4000);
    let mut out = [0; 1600];
    assert_eq!(link.receive(&mut bus, &mut out), Ok(Some(6)));
    assert_eq!(&out[..6], &[1, 2, 3, 4, 5, 6]);
    assert_eq!(link.next_event(&mut bus, 0).unwrap().map(|event| event.kind), Some(16), "the event, kept");
    assert!(bus.steps.is_empty());
}

#[test]
fn frames_go_only_while_the_window_is_open() {
    let mut link = Link::new(0x1800_4000);
    let mut bus = Script::of(vec![]);
    assert_eq!(link.send(&mut bus, &[1, 2, 3]), Ok(false), "shut until the firmware says otherwise");

    let mut steps: Vec<Step> = frame_read_in(2, &[0x20, 0, 0, 0, 9], 1).into();
    let mut sent = [0; 64];
    let length = data::encode(&mut sent, 0, &[1, 2, 3]).unwrap();
    steps.push(packets(true, sent[..length].to_vec()));
    let mut bus = Script::of(steps);
    link.receive(&mut bus, &mut [0; 64]).unwrap();
    assert_eq!(link.send(&mut bus, &[1, 2, 3]), Ok(true), "a window of 1 lets frame 0 go");
    assert_eq!(link.send(&mut bus, &[1, 2, 3]), Ok(false), "and no more");
    assert!(bus.steps.is_empty());
}
