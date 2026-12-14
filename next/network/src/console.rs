//! The console over UDP. The kernel broadcasts its output until a host with an address
//! sends it input, and from then on sends it only to that host, as `Listener` decides.
//! An empty datagram of input is how a host asks for the output without typing anything.
//!
//! Each datagram of output starts with a header: a number for this boot of the kernel,
//! then the datagram's number within it, both 16 bits and little-endian. A host on the
//! network twice hears each broadcast twice, and these let it drop the copy, and notice
//! datagrams that never came. Input has no header.

use crate::frame::{Host, EVERYONE, UNSPECIFIED_ADDRESS};

/// The UDP ports: the kernel sends its output to the first, and takes input from
/// datagrams to the second, as it would from serial. Two ports, so that a host
/// broadcasting input doesn't hear its own. "KI" and "KJ", for Kitsune.
pub const OUTPUT_PORT: u16 = 0x4B49;
pub const INPUT_PORT: u16 = 0x4B4A;

pub const HEADER_BYTES: usize = 4;

pub fn header(boot: u16, sequence: u16) -> [u8; HEADER_BYTES] {
    let [boot_low, boot_high] = boot.to_le_bytes();
    let [sequence_low, sequence_high] = sequence.to_le_bytes();
    [boot_low, boot_high, sequence_low, sequence_high]
}

/// A datagram of output, split into its header and the text after it.
#[derive(Debug, PartialEq, Eq)]
pub struct Output<'a> {
    pub boot: u16,
    pub sequence: u16,
    pub text: &'a [u8],
}

/// `None` if it's too short to have a header.
pub fn parse(datagram: &[u8]) -> Option<Output<'_>> {
    let (header, text) = datagram.split_at_checked(HEADER_BYTES)?;
    Some(Output { boot: u16::from_le_bytes([header[0], header[1]]), sequence: u16::from_le_bytes([header[2], header[3]]), text })
}

/// Who the kernel's output goes to: every host, until one with an address sends input,
/// and then only the last one that did.
#[derive(Default)]
pub struct Listener {
    host: Option<Host>,
}

impl Listener {
    /// Notes that `from` sent input, and returns whether that changed who's listening. A
    /// host with no address can't be sent to, so it changes nothing.
    pub fn heard_from(&mut self, from: Host) -> bool {
        if from.address == UNSPECIFIED_ADDRESS || self.host == Some(from) {
            return false;
        }
        self.host = Some(from);
        true
    }

    pub fn host(&self) -> Option<Host> {
        self.host
    }

    /// Where output from `us` goes: to the listener, if there is one and `us` has an
    /// address to send from, and otherwise to every host.
    pub fn destination(&self, us: Host) -> Host {
        match self.host {
            Some(host) if us.address != UNSPECIFIED_ADDRESS => host,
            _ => EVERYONE,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Seen {
    /// The next datagram, after `lost` others that never arrived.
    New { lost: u16 },
    /// One already seen, or older than one that was: a copy, so drop it.
    Repeat,
}

/// Tells new datagrams from copies, by their headers.
#[derive(Default)]
pub struct Deduplicator {
    /// The boot heard from last, and the sequence number it should send next.
    expected: Option<(u16, u16)>,
}

/// Sequence numbers wrap, so one counts as ahead of another if it's less than half the
/// range ahead, and behind otherwise.
const HALF_RANGE: u16 = 1 << 15;

impl Deduplicator {
    pub fn see(&mut self, boot: u16, sequence: u16) -> Seen {
        let lost = match self.expected {
            // A new boot starts afresh, as is the first heard: earlier datagrams were sent
            // before anyone was listening, so they aren't counted as lost.
            Some((expected_boot, _)) if expected_boot != boot => 0,
            None => 0,
            Some((_, next)) => {
                let ahead = sequence.wrapping_sub(next);
                if ahead >= HALF_RANGE {
                    return Seen::Repeat;
                }
                ahead
            }
        };
        self.expected = Some((boot, sequence.wrapping_add(1)));
        Seen::New { lost }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_reads_back() {
        let mut datagram = header(0xBEEF, 0x1234).to_vec();
        datagram.extend(b"text");
        assert_eq!(parse(&datagram), Some(Output { boot: 0xBEEF, sequence: 0x1234, text: b"text" }));
        assert_eq!(datagram[..HEADER_BYTES], [0xEF, 0xBE, 0x34, 0x12], "little-endian");
    }

    #[test]
    fn a_header_alone_is_an_empty_datagram_and_less_is_refused() {
        assert_eq!(parse(&header(1, 2)), Some(Output { boot: 1, sequence: 2, text: b"" }));
        assert_eq!(parse(&[1, 2, 3]), None);
    }

    /// What a deduplicator makes of a run of sequence numbers from one boot.
    fn seen(sequences: &[u16]) -> Vec<Seen> {
        let mut deduplicator = Deduplicator::default();
        sequences.iter().map(|&sequence| deduplicator.see(7, sequence)).collect()
    }

    #[test]
    fn copies_arriving_together_are_dropped() {
        assert_eq!(seen(&[0, 0, 1, 1]), [Seen::New { lost: 0 }, Seen::Repeat, Seen::New { lost: 0 }, Seen::Repeat]);
    }

    #[test]
    fn a_copy_arriving_after_the_next_datagram_is_dropped() {
        assert_eq!(seen(&[5, 6, 5, 7]), [Seen::New { lost: 0 }, Seen::New { lost: 0 }, Seen::Repeat, Seen::New { lost: 0 }]);
    }

    #[test]
    fn a_gap_counts_what_was_lost() {
        assert_eq!(seen(&[1, 2, 5]), [Seen::New { lost: 0 }, Seen::New { lost: 0 }, Seen::New { lost: 2 }]);
    }

    #[test]
    fn listening_late_loses_nothing() {
        assert_eq!(seen(&[300]), [Seen::New { lost: 0 }]);
    }

    #[test]
    fn half_the_range_ahead_counts_as_behind() {
        assert_eq!(seen(&[0, 1 + HALF_RANGE]), [Seen::New { lost: 0 }, Seen::Repeat]);
        assert_eq!(seen(&[0, HALF_RANGE]), [Seen::New { lost: 0 }, Seen::New { lost: HALF_RANGE - 1 }]);
    }

    #[test]
    fn numbers_wrap_around() {
        assert_eq!(seen(&[u16::MAX, 0, u16::MAX, 2]), [Seen::New { lost: 0 }, Seen::New { lost: 0 }, Seen::Repeat, Seen::New { lost: 1 }]);
    }

    const US: Host = Host { mac: [0xDC, 0xA6, 0x32, 0x8C, 0x10, 0x67], address: [192, 168, 50, 41] };
    const PC: Host = Host { mac: [0xD8, 0xBB, 0xC1, 0xCD, 0xC8, 0xFD], address: [192, 168, 50, 58] };
    const LAPTOP: Host = Host { mac: [0x02, 0, 0, 0, 0, 1], address: [192, 168, 50, 77] };

    #[test]
    fn output_goes_to_everyone_until_someone_sends_input() {
        let mut listener = Listener::default();
        assert_eq!(listener.destination(US), EVERYONE);
        assert!(listener.heard_from(PC), "a change");
        assert_eq!(listener.destination(US), PC);
        assert!(!listener.heard_from(PC), "the same host again changes nothing");
        assert_eq!(listener.destination(US), PC);
    }

    #[test]
    fn the_last_host_to_send_input_is_the_one_listening() {
        let mut listener = Listener::default();
        listener.heard_from(PC);
        assert!(listener.heard_from(LAPTOP));
        assert_eq!(listener.destination(US), LAPTOP);
    }

    #[test]
    fn a_host_with_no_address_cant_be_sent_to() {
        let mut listener = Listener::default();
        assert!(!listener.heard_from(Host { mac: PC.mac, address: UNSPECIFIED_ADDRESS }));
        assert_eq!(listener.destination(US), EVERYONE);
        assert_eq!(listener.host(), None);
    }

    #[test]
    fn with_no_address_to_send_from_output_goes_to_everyone() {
        let mut listener = Listener::default();
        listener.heard_from(PC);
        assert_eq!(listener.destination(Host { mac: US.mac, address: UNSPECIFIED_ADDRESS }), EVERYONE);
    }

    #[test]
    fn a_new_boot_starts_again_from_any_number() {
        let mut deduplicator = Deduplicator::default();
        assert_eq!(deduplicator.see(1, 40), Seen::New { lost: 0 });
        assert_eq!(deduplicator.see(2, 0), Seen::New { lost: 0 }, "not taken as old");
        assert_eq!(deduplicator.see(2, 1), Seen::New { lost: 0 });
        assert_eq!(deduplicator.see(2, 1), Seen::Repeat);
    }
}
