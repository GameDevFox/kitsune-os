//! Sends a file straight into the Pi's upload memory over the network, as
//! `network::transfer` describes, without going through `cargo server`: many chunks at
//! once, each a datagram, resending only what was lost. Finds the Pi by broadcasting.

use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use network::transfer::{self, Area, Sender, State, Status, CHUNK_BYTES, CHUNK_HEADER_BYTES};

/// How long to wait for a status before asking again.
const STATUS_WAIT: Duration = Duration::from_millis(200);
/// Asks in a row with no answer before giving up.
const MAX_ASKS: u32 = 10;
/// Chunks sent between asks: about 180 KB, well within the Pi's 256 receive buffers.
const WINDOW: usize = 128;
const LARGEST_DATAGRAM: usize = 2048;

pub enum Error {
    /// Nothing on the network answered, so the Pi isn't reachable this way.
    NoAnswer,
    Failed(String),
}

pub struct Sent {
    pub pi: SocketAddr,
    pub seconds: f32,
    pub resends: u32,
}

struct Link {
    socket: UdpSocket,
    pi: SocketAddr,
}

impl Link {
    /// Broadcasts an ask, and takes whoever answers it as the Pi.
    fn find() -> Result<Self, Error> {
        let failed = |error: std::io::Error| Error::Failed(error.to_string());
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(failed)?;
        socket.set_broadcast(true).map_err(failed)?;
        socket.set_read_timeout(Some(STATUS_WAIT)).map_err(failed)?;
        let everyone = SocketAddrV4::new(Ipv4Addr::BROADCAST, transfer::PORT);
        for _ in 0..MAX_ASKS / 2 {
            socket.send_to(&transfer::ask(), everyone).map_err(failed)?;
            if let Some((_, pi)) = receive_status(&socket).map_err(failed)? {
                return Ok(Self { socket, pi });
            }
        }
        Err(Error::NoAnswer)
    }

    fn send(&self, datagram: &[u8]) -> Result<(), String> {
        self.socket.send_to(datagram, self.pi).map(|_| ()).map_err(|error| error.to_string())
    }

    /// Sends `request`, until a status for `session` comes back.
    fn exchange(&self, request: &[u8], session: u32) -> Result<Status, String> {
        for _ in 0..MAX_ASKS {
            self.send(request)?;
            let deadline = Instant::now() + STATUS_WAIT;
            while Instant::now() < deadline {
                match receive_status(&self.socket).map_err(|error| error.to_string())? {
                    Some((status, from)) if from == self.pi && status.session == session => return Ok(status),
                    // Another session's, or a late answer to an earlier start: skip it.
                    Some(_) => continue,
                    None => break,
                }
            }
        }
        Err(format!("no answer from the Pi at {}", self.pi))
    }
}

/// The next status to arrive, and who sent it, or `None` if none came in time.
fn receive_status(socket: &UdpSocket) -> std::io::Result<Option<(Status, SocketAddr)>> {
    let mut datagram = [0; LARGEST_DATAGRAM];
    loop {
        match socket.recv_from(&mut datagram) {
            Ok((length, from)) => {
                if let Some(status) = Status::parse(&datagram[..length]) {
                    return Ok(Some((status, from)));
                }
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Ok(None),
            Err(error) => return Err(error),
        }
    }
}

/// Sends `contents`, whose CRC-32 is `crc32`, into the Pi's upload memory, and returns once
/// it has all arrived and the Pi has checked it.
pub fn send(contents: &[u8], crc32: u32) -> Result<Sent, Error> {
    let link = Link::find()?;
    let size = u32::try_from(contents.len()).map_err(|_| Error::Failed("that's too big".to_string()))?;
    // Differs from run to run, so nothing from an earlier one is taken for this one's.
    let session = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |time| time.subsec_nanos() | 1);
    let started = Instant::now();
    let mut status = link.exchange(&transfer::start(session, Area::Upload, size, crc32), session).map_err(Error::Failed)?;
    let mut sender = Sender::new(size);
    let mut sent = 0;
    let mut datagram = [0; CHUNK_HEADER_BYTES + CHUNK_BYTES];
    while status.state == State::Receiving {
        let mut next = [0; WINDOW];
        let count = sender.next(&status, &mut next);
        for &number in &next[..count] {
            let length = transfer::chunk(session, number, contents, &mut datagram);
            link.send(&datagram[..length]).map_err(Error::Failed)?;
        }
        sent += count as u32;
        status = link.exchange(&transfer::ask(), session).map_err(Error::Failed)?;
    }
    let failed = |what: &str| Err(Error::Failed(format!("the Pi {what}")));
    match status.state {
        State::Complete => Ok(Sent { pi: link.pi, seconds: started.elapsed().as_secs_f32(), resends: sent - transfer::chunk_count(size) }),
        State::BadChecksum => failed("got every chunk, but the checksum was wrong"),
        State::Refused => failed("refused it, as it's too big for its upload memory"),
        _ => failed("stopped the transfer"),
    }
}
