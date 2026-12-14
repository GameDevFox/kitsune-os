//! A scripted bus: each command expected in turn, with its argument, and the answer to give.
#![allow(dead_code)]

use std::collections::VecDeque;

use sdio::{direct_argument, Bus, Command, Data, Error};

/// For a data command, the bytes it reads or should write, with its block size and count.
pub struct Moved {
    pub bytes: Vec<u8>,
    pub block_bytes: usize,
    pub blocks: u32,
}

pub struct Step {
    pub index: u8,
    pub argument: u32,
    pub answer: Result<u32, Error>,
    pub data: Option<Moved>,
}

pub struct Script {
    pub steps: VecDeque<Step>,
    pub waited: u32,
}

impl Script {
    pub fn new(steps: &[(u8, u32, Result<u32, Error>)]) -> Self {
        Self::of(steps.iter().map(|&(index, argument, answer)| Step { index, argument, answer, data: None }).collect())
    }

    pub fn of(steps: Vec<Step>) -> Self {
        Self { steps: steps.into(), waited: 0 }
    }

    fn next(&mut self, command: Command, argument: u32) -> Step {
        let step = self.steps.pop_front().expect("no more commands expected");
        assert_eq!((command.index, argument), (step.index, step.argument), "an unexpected command");
        step
    }
}

impl Bus for Script {
    fn send(&mut self, command: Command, argument: u32) -> Result<u32, Error> {
        let step = self.next(command, argument);
        assert!(step.data.is_none(), "a data command sent without data");
        step.answer
    }

    fn send_data(&mut self, command: Command, argument: u32, data: Data, block_bytes: usize, blocks: u32) -> Result<u32, Error> {
        let step = self.next(command, argument);
        let moved = step.data.expect("data sent with a command that has none");
        assert_eq!((block_bytes, blocks), (moved.block_bytes, moved.blocks), "the wrong blocks");
        match data {
            Data::Read(buffer) => buffer.copy_from_slice(&moved.bytes),
            Data::Write(bytes) => assert_eq!(bytes, &moved.bytes[..], "the wrong bytes written"),
        }
        step.answer
    }

    fn wait_microseconds(&mut self, microseconds: u32) {
        self.waited += microseconds;
    }
}

/// CMD52 reads of function 0, at each address, giving each byte.
pub fn reads(bytes: &[(u32, u8)]) -> Vec<(u8, u32, Result<u32, Error>)> {
    bytes.iter().map(|&(address, byte)| (52, address << 9, Ok(u32::from(byte)))).collect()
}

/// CMD52 writes of `function`, at each address, each answered with the byte.
pub fn writes(function: u32, bytes: &[(u32, u8)]) -> Vec<(u8, u32, Result<u32, Error>)> {
    bytes.iter().map(|&(address, byte)| (52, direct_argument(function, address, Some(byte)), Ok(u32::from(byte)))).collect()
}
