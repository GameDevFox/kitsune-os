//! Waiting for the Pi to come back after a reboot, by watching its serial output through
//! `cargo server` rather than polling: the user's idea, 2026-12-12. A boot counts once the
//! kernel has printed its name and then got an address, as everything sent over the
//! network needs that. Its name first, so a lease renewed by the kernel still running
//! before the reset can't pass for a new boot.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::server::{encode, post, Viewer};
use protocol::Message;

/// The kernel's first line, in `kernel/src/main.rs`.
const STARTED: &str = "Kitsune OS";
/// The line `kernel/src/net/report.rs` prints once it has an address.
const ADDRESSED: &str = "Ethernet: address ";
/// About 8 seconds is usual, from the reset to an address; more means something's wrong.
const BOOT_TIMEOUT: Duration = Duration::from_secs(30);
/// Lines kept to show what was seen, if it never booted.
const RECENT_LINES: usize = 8;
const READ_BYTES: usize = 4096;

/// What the watcher has seen of a boot so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Started,
    Addressed,
}

/// Follows the serial output a byte at a time, a line at a time.
#[derive(Debug)]
pub struct BootWatch {
    line: Vec<u8>,
    stage: Stage,
    recent: VecDeque<String>,
}

impl Default for BootWatch {
    fn default() -> Self {
        Self { line: Vec::new(), stage: Stage::Waiting, recent: VecDeque::new() }
    }
}

impl BootWatch {
    /// Takes in more output, and says how far the boot has got.
    pub fn push(&mut self, bytes: &[u8]) -> Stage {
        for &byte in bytes {
            if byte != b'\n' {
                self.line.push(byte);
                continue;
            }
            let line = String::from_utf8_lossy(&self.line).trim().to_string();
            self.line.clear();
            self.stage = match self.stage {
                Stage::Waiting if line.contains(STARTED) => Stage::Started,
                Stage::Started if line.contains(ADDRESSED) => Stage::Addressed,
                stage => stage,
            };
            if !line.is_empty() {
                self.recent.push_back(line);
                if self.recent.len() > RECENT_LINES {
                    self.recent.pop_front();
                }
            }
        }
        self.stage
    }

    /// The last lines seen, for saying why a wait failed.
    pub fn recent(&self) -> Vec<String> {
        self.recent.iter().cloned().collect()
    }
}

/// Reboots, and returns once the new kernel has an address, or fails after `BOOT_TIMEOUT`
/// with what it saw.
pub fn reboot_and_wait(trial: bool) -> Result<(), String> {
    // Watching starts before the reboot is sent, so the new kernel's first line is never missed.
    let mut viewer = Viewer::connect()?;
    post(&encode(Message::Reboot { trial }))?;
    let started = Instant::now();
    let mut watch = BootWatch::default();
    let mut bytes = [0; READ_BYTES];
    while started.elapsed() < BOOT_TIMEOUT {
        let count = viewer.read(&mut bytes)?;
        if watch.push(&bytes[..count]) == Stage::Addressed {
            println!("upload: back up, with an address, {:.1} s after the reboot", started.elapsed().as_secs_f32());
            return Ok(());
        }
    }
    let seen = match watch.recent() {
        lines if lines.is_empty() => "nothing at all on serial".to_string(),
        lines => format!("its last lines:\n  {}", lines.join("\n  ")),
    };
    let how_far = match watch.stage {
        Stage::Waiting => "no new kernel started",
        Stage::Started => "the kernel started but got no address",
        Stage::Addressed => unreachable!("an address returns at once"),
    };
    Err(format!("not back after {} s: {how_far}; {seen}", BOOT_TIMEOUT.as_secs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOOT: &[u8] = b"MESS:00:00:05.1: Starting\r\nKitsune OS\r\nReady 935 ms after the kernel started.\r\n\x1b[0m Ethernet: address 192.168.50.41/24 from 192.168.50.1.\r\n";

    #[test]
    fn output_with_no_boot_in_it_leaves_it_waiting() {
        let mut watch = BootWatch::default();
        assert_eq!(watch.push(b"USB: hub port 4: not addressed.\r\nxHCI: answered.\r\n"), Stage::Waiting);
    }

    #[test]
    fn a_boot_is_its_name_then_an_address() {
        let mut watch = BootWatch::default();
        assert_eq!(watch.push(BOOT), Stage::Addressed);
    }

    #[test]
    fn an_address_with_no_new_kernel_before_it_is_not_a_boot() {
        let mut watch = BootWatch::default();
        assert_eq!(watch.push(b"Ethernet: address 192.168.50.41/24 from 192.168.50.1.\r\n"), Stage::Waiting);
        assert_eq!(watch.push(b"Kitsune OS\r\n"), Stage::Started);
    }

    #[test]
    fn lines_ending_in_a_bare_newline_count_too() {
        let mut watch = BootWatch::default();
        assert_eq!(watch.push(b"Kitsune OS\nEthernet: address 192.168.50.41/24 from 192.168.50.1.\n"), Stage::Addressed);
    }

    #[test]
    fn a_line_split_across_reads_counts_once_it_ends() {
        let mut watch = BootWatch::default();
        let (first, second) = BOOT.split_at(BOOT.len() - 10);
        assert_eq!(watch.push(first), Stage::Started);
        assert_eq!(watch.push(second), Stage::Addressed);
    }

    #[test]
    fn only_the_last_few_lines_are_kept() {
        let mut watch = BootWatch::default();
        for line in 0..RECENT_LINES + 3 {
            watch.push(format!("line {line}\r\n\r\n").as_bytes());
        }
        let recent = watch.recent();
        assert_eq!(recent.len(), RECENT_LINES);
        assert_eq!(recent.first().map(String::as_str), Some("line 3"));
        assert_eq!(recent.last().map(String::as_str), Some(format!("line {}", RECENT_LINES + 2).as_str()));
    }
}
