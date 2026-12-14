//! The kernel's console over the network, in place of serial, with `--network`. Its output
//! goes to viewers as serial output does, less the copies a machine on the network twice
//! hears. The kernel broadcasts until someone sends it input, so once the server hears it
//! from an address, it sends an empty datagram there, and the kernel's output then comes
//! only here. Input is broadcast until then, and sent straight to the kernel after. See
//! `network::console` for the format.

use std::io::{self, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use network::console::{parse, Deduplicator, Seen, INPUT_PORT, OUTPUT_PORT};
use network::frame::MAX_UDP_PAYLOAD_BYTES;
use socket2::{Domain, Protocol, Socket, Type};

use crate::{SharedHub, SharedWriter};

/// The broadcast that stays on this network, which every host hears.
const BROADCAST: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::BROADCAST, INPUT_PORT);
/// More than any datagram the kernel sends.
const LARGEST_DATAGRAM: usize = 2048;

/// Sends what's written to the kernel as input, in datagrams the kernel can take whole.
/// Clones share where that goes.
pub struct Input {
    socket: UdpSocket,
    destination: Arc<Mutex<SocketAddrV4>>,
}

impl Input {
    pub fn open() -> io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.set_broadcast(true)?;
        Ok(Self { socket, destination: Arc::new(Mutex::new(BROADCAST)) })
    }

    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self { socket: self.socket.try_clone()?, destination: self.destination.clone() })
    }

    /// Sends input only to `kernel` from now on, and an empty datagram there now, which
    /// asks it to send its output only here.
    pub fn greet(&self, kernel: Ipv4Addr) -> io::Result<()> {
        let destination = {
            let mut destination = self.destination.lock().unwrap();
            destination.set_ip(kernel);
            *destination
        };
        self.socket.send_to(&[], destination).map(|_| ())
    }
}

impl Write for Input {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let piece = &bytes[..bytes.len().min(MAX_UDP_PAYLOAD_BYTES)];
        let destination = *self.destination.lock().unwrap();
        self.socket.send_to(piece, destination)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A socket for the kernel's output that others, such as `tools/netconsole.py`, can also
/// listen on: each gets every broadcast.
pub fn open_output() -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, OUTPUT_PORT).into())?;
    Ok(socket.into())
}

/// Passes the kernel's output to `share`, dropping copies and repeats, and logging any
/// datagrams lost. Greets the kernel through `input` when first heard from an address, and
/// again after it reboots or moves, as it then forgets. Returns only if the socket fails.
pub fn share_output(socket: &UdpSocket, input: &Input, mut share: impl FnMut(&[u8])) -> io::Error {
    let mut deduplicator = Deduplicator::default();
    let mut greeted = None;
    let mut datagram = [0; LARGEST_DATAGRAM];
    loop {
        let (length, sender) = match socket.recv_from(&mut datagram) {
            Ok(received) => received,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return error,
        };
        let Some(output) = parse(&datagram[..length]) else { continue };
        let Seen::New { lost } = deduplicator.see(output.boot, output.sequence) else { continue };
        if lost > 0 {
            println!("server: {lost} datagrams from the kernel were lost");
        }
        if let Some(kernel) = to_greet(greeted, output.boot, sender) {
            let address = kernel.1;
            match input.greet(address) {
                Ok(()) => println!("server: the kernel is at {address}, so talking to it directly"),
                Err(error) => println!("server: could not greet the kernel at {address}: {error}"),
            }
            greeted = Some(kernel);
        }
        share(output.text);
    }
}

/// The kernel to greet, as its boot and address, if output from `sender` in `boot` calls
/// for it: it has an address to send to, and hasn't been greeted there since it booted.
fn to_greet(greeted: Option<(u16, Ipv4Addr)>, boot: u16, sender: SocketAddr) -> Option<(u16, Ipv4Addr)> {
    let SocketAddr::V4(sender) = sender else { return None };
    let kernel = (boot, *sender.ip());
    (!sender.ip().is_unspecified() && greeted != Some(kernel)).then_some(kernel)
}

/// Shares the kernel's console over the network, in place of serial.
pub fn run(hub: &SharedHub, writer: &SharedWriter) -> ExitCode {
    let output = match open_output() {
        Ok(socket) => socket,
        Err(error) => {
            eprintln!("server: could not listen for the kernel's output: {error}");
            return ExitCode::FAILURE;
        }
    };
    let input = match Input::open().and_then(|input| Ok((input.try_clone()?, input))) {
        Ok((greeter, input)) => {
            *writer.lock().unwrap() = Some(Box::new(input));
            greeter
        }
        Err(error) => {
            eprintln!("server: could not open a socket for the kernel's input: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!("server: talking to the kernel over the network, on UDP ports {} and {}", OUTPUT_PORT, INPUT_PORT);
    let error = share_output(&output, &input, |text| hub.lock().unwrap().broadcast(text));
    eprintln!("server: lost the network: {error}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;
    use network::console::header;
    use std::sync::mpsc;
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(2);
    const QUIET: Duration = Duration::from_millis(200);
    /// Also this machine, but not the address the stand-in kernel listens on.
    const NOT_THE_KERNEL: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

    /// A stand-in for the kernel on this machine, on private ports so a real kernel can't
    /// interfere: a socket it sends output from, and one its input arrives at.
    struct Kernel {
        output: UdpSocket,
        input: UdpSocket,
    }

    impl Kernel {
        fn new() -> Self {
            let input = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
            input.set_read_timeout(Some(QUIET)).unwrap();
            Self { output: UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap(), input }
        }

        /// An `Input` whose datagrams go to this kernel's input port, but at another
        /// address, which it doesn't hear, as before a greeting. Not 0.0.0.0, as Linux
        /// delivers what's sent there to this machine.
        fn server_input(&self) -> Input {
            let SocketAddr::V4(address) = self.input.local_addr().unwrap() else { unreachable!() };
            let destination = SocketAddrV4::new(NOT_THE_KERNEL, address.port());
            Input { socket: UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap(), destination: Arc::new(Mutex::new(destination)) }
        }

        /// The datagrams of input that arrived, until none came for a while.
        fn inputs(&self) -> Vec<Vec<u8>> {
            let mut datagram = [0; LARGEST_DATAGRAM];
            std::iter::from_fn(|| self.input.recv(&mut datagram).ok().map(|length| datagram[..length].to_vec())).collect()
        }
    }

    /// Sends `datagrams` from `kernel` to a server, and returns the text it shared.
    fn shared(kernel: &Kernel, datagrams: &[Vec<u8>]) -> Vec<u8> {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = socket.local_addr().unwrap();
        let (sender, receiver) = mpsc::channel();
        let input = kernel.server_input();
        std::thread::spawn(move || share_output(&socket, &input, |text| sender.send(text.to_vec()).unwrap()));
        for datagram in datagrams {
            kernel.output.send_to(datagram, address).unwrap();
        }
        let mut text = Vec::new();
        while let Ok(piece) = receiver.recv_timeout(QUIET) {
            text.extend(piece);
        }
        text
    }

    fn datagram_from_boot(boot: u16, sequence: u16, text: &str) -> Vec<u8> {
        let mut datagram = header(boot, sequence).to_vec();
        datagram.extend(text.as_bytes());
        datagram
    }

    fn datagram(sequence: u16, text: &str) -> Vec<u8> {
        datagram_from_boot(1, sequence, text)
    }

    #[test]
    fn output_is_shared_in_order_without_its_copies() {
        let datagrams = [datagram(0, "one "), datagram(0, "one "), datagram(1, "two "), datagram(0, "one "), datagram(2, "three")];
        assert_eq!(shared(&Kernel::new(), &datagrams), b"one two three");
    }

    #[test]
    fn a_datagram_too_short_for_a_header_is_ignored() {
        assert_eq!(shared(&Kernel::new(), &[vec![1, 2], datagram(0, "fine")]), b"fine");
    }

    #[test]
    fn the_kernel_is_greeted_once_a_boot() {
        let kernel = Kernel::new();
        let datagrams = [datagram(0, "a"), datagram(1, "b"), datagram_from_boot(2, 0, "c"), datagram_from_boot(2, 1, "d")];
        shared(&kernel, &datagrams);
        assert_eq!(kernel.inputs(), [Vec::<u8>::new(), Vec::new()], "one empty datagram for each boot");
    }

    #[test]
    fn a_copy_isnt_greeted_again() {
        let kernel = Kernel::new();
        shared(&kernel, &[datagram(0, "a"), datagram(0, "a")]);
        assert_eq!(kernel.inputs().len(), 1);
    }

    #[test]
    fn a_kernel_with_no_address_yet_isnt_greeted() {
        let before_dhcp = SocketAddr::from((Ipv4Addr::UNSPECIFIED, OUTPUT_PORT));
        assert_eq!(to_greet(None, 1, before_dhcp), None);
        let after = SocketAddr::from(([192, 168, 50, 41], OUTPUT_PORT));
        assert_eq!(to_greet(None, 1, after), Some((1, Ipv4Addr::new(192, 168, 50, 41))));
        assert_eq!(to_greet(Some((1, Ipv4Addr::new(192, 168, 50, 40))), 1, after), Some((1, Ipv4Addr::new(192, 168, 50, 41))), "it moved");
    }

    #[test]
    fn once_greeted_input_goes_to_the_kernel() {
        let kernel = Kernel::new();
        let input = kernel.server_input();
        let mut writer = input.try_clone().unwrap();
        writer.write_all(b"unheard").unwrap();
        input.greet(Ipv4Addr::LOCALHOST).unwrap();
        writer.write_all(b"typed").unwrap();
        assert_eq!(kernel.inputs(), [b"".to_vec(), b"typed".to_vec()], "only what came after the greeting");
    }

    #[test]
    fn input_goes_out_in_pieces_the_kernel_can_take() {
        let kernel = Kernel::new();
        kernel.input.set_read_timeout(Some(WAIT)).unwrap();
        let mut input = kernel.server_input();
        input.destination.lock().unwrap().set_ip(Ipv4Addr::LOCALHOST);
        let extra = 10;
        input.write_all(&vec![7; MAX_UDP_PAYLOAD_BYTES + extra]).unwrap();
        let mut datagram = [0; LARGEST_DATAGRAM];
        assert_eq!(kernel.input.recv(&mut datagram).unwrap(), MAX_UDP_PAYLOAD_BYTES);
        assert_eq!(kernel.input.recv(&mut datagram).unwrap(), extra);
    }
}
