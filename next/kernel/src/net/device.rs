//! The network's device, for smoltcp: the GENET controller, `board::ethernet`, or the Wi-Fi
//! chip, `wifi::Radio`, whichever carries the network now. It hands smoltcp each frame
//! received, and sends each it builds.

use network::frame::MAX_FRAME_BYTES;
use smoltcp::phy::{self, DeviceCapabilities, Medium};
use smoltcp::time::Instant;

use crate::board::ethernet::Ethernet;
use crate::wifi;

/// What carries the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carrier {
    Cable,
    WiFi,
}

/// The device, as smoltcp's, counting what the cable receives.
pub struct Device {
    pub ethernet: Ethernet,
    pub carrier: Carrier,
    pub received: [u8; MAX_FRAME_BYTES],
    pub sending: [u8; MAX_FRAME_BYTES],
    /// Every frame received by cable since boot, and those the controller marked damaged
    /// or too long.
    pub frames: u32,
    pub damaged: u32,
}

pub struct Received<'a>(&'a [u8]);

impl phy::RxToken for Received<'_> {
    fn consume<R, F: FnOnce(&[u8]) -> R>(self, f: F) -> R {
        f(self.0)
    }
}

pub struct Sending<'a> {
    /// The controller, or `None` for Wi-Fi.
    ethernet: Option<&'a mut Ethernet>,
    buffer: &'a mut [u8; MAX_FRAME_BYTES],
}

impl phy::TxToken for Sending<'_> {
    fn consume<R, F: FnOnce(&mut [u8]) -> R>(self, length: usize, f: F) -> R {
        let result = f(&mut self.buffer[..length]);
        // A frame lost, such as with no link, is for the protocols above to notice.
        match self.ethernet {
            Some(ethernet) => {
                let _ = ethernet.send(&self.buffer[..length]);
            }
            None => {
                if let Some(radio) = wifi::running() {
                    radio.send(&self.buffer[..length]);
                }
            }
        }
        result
    }
}

impl phy::Device for Device {
    type RxToken<'a> = Received<'a>;
    type TxToken<'a> = Sending<'a>;

    fn receive(&mut self, _now: Instant) -> Option<(Self::RxToken<'_>, Self::TxToken<'_>)> {
        let Self { ethernet, carrier, received, sending, frames, damaged } = self;
        if *carrier == Carrier::WiFi {
            let length = wifi::running()?.receive(received)?;
            return Some((Received(&received[..length]), Sending { ethernet: None, buffer: sending }));
        }
        loop {
            let length = ethernet.receive(received)?;
            *frames = frames.wrapping_add(1);
            if length == 0 {
                *damaged = damaged.wrapping_add(1);
                continue;
            }
            return Some((Received(&received[..length]), Sending { ethernet: Some(ethernet), buffer: sending }));
        }
    }

    fn transmit(&mut self, _now: Instant) -> Option<Self::TxToken<'_>> {
        let ethernet = (self.carrier == Carrier::Cable).then_some(&mut self.ethernet);
        Some(Sending { ethernet, buffer: &mut self.sending })
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut capabilities = DeviceCapabilities::default();
        capabilities.medium = Medium::Ethernet;
        // For Ethernet, smoltcp counts the frame's header in this.
        capabilities.max_transmission_unit = MAX_FRAME_BYTES;
        capabilities
    }
}
