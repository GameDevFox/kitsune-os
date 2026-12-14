//! The BCM2711's Ethernet controller, a GENET v5, and the BCM54213PE PHY it reaches over
//! MDIO. Broadcom publishes nothing on GENET, so the registers and the order they're set
//! in come from U-Boot's `drivers/net/bcmgenet.c`, a small polling driver for the Pi 4,
//! checked against Linux's `drivers/net/ethernet/broadcom/genet/`.
//!
//! It polls, with no interrupts. Sending waits for each frame to go, and receiving
//! takes whatever frames have arrived. `rings.rs` holds the DMA rings for both.

mod rings;

use core::ptr::{read_volatile, write_volatile};

use network::frame::MacAddress;
use network::phy::{self, Link, Speed};

use super::microseconds;

// The system block: the controller's version, and how it's wired to the PHY.
const SYS_REV_CTRL: usize = 0x00;
const SYS_PORT_CTRL: usize = 0x04;
const SYS_RBUF_FLUSH_CTRL: usize = 0x08;
/// The PHY is outside the chip, reached over RGMII.
const PORT_MODE_EXT_GPHY: u32 = 3;
/// GENET v5 reports a major version of 6.
const REVISION_MAJOR_SHIFT: u32 = 24;
const REVISION_MINOR_SHIFT: u32 = 16;
const REVISION_FIELD_MASK: u32 = 0xF;
const MAJOR_FOR_V5: u32 = 6;
const RBUF_FLUSH: u32 = 1 << 1;

// RGMII's out-of-band link signalling, which the MAC needs told the link is up.
const EXT_RGMII_OOB_CTRL: usize = 0x8C;
const RGMII_LINK: u32 = 1 << 4;
const OOB_DISABLE: u32 = 1 << 5;
const RGMII_MODE_EN: u32 = 1 << 6;
/// Turns off the MAC's own clock delay, as the tree's `rgmii-rxid` leaves delays to the PHY.
const ID_MODE_DIS: u32 = 1 << 16;

const RBUF_CTRL: usize = 0x300;
const RBUF_TBUF_SIZE_CTRL: usize = 0x3B4;
/// Received frames start 2 bytes in, so the IP header after the 14-byte Ethernet header
/// is word-aligned. Set as U-Boot and Linux do, though nothing is received yet.
const RBUF_ALIGN_2B: u32 = 1 << 1;
/// Both drivers write this, and neither says what it means.
const TBUF_SIZE_CTRL_VALUE: u32 = 1;

// The UniMAC, which turns bytes into frames on the wire.
const UMAC_CMD: usize = 0x808;
const UMAC_MAC0: usize = 0x80C;
const UMAC_MAC1: usize = 0x810;
const UMAC_MAX_FRAME_LEN: usize = 0x814;
const UMAC_TX_FLUSH: usize = 0xB34;
const UMAC_MIB_CTRL: usize = 0xD80;
const CMD_TX_EN: u32 = 1 << 0;
const CMD_RX_EN: u32 = 1 << 1;
const CMD_SPEED_SHIFT: u32 = 2;
const CMD_SW_RESET: u32 = 1 << 13;
/// Loops the MAC back on itself during the reset, so it has a steady receive clock.
const CMD_LCL_LOOP_EN: u32 = 1 << 15;
const MIB_RESET_RX: u32 = 1 << 0;
const MIB_RESET_RUNT: u32 = 1 << 1;
const MIB_RESET_TX: u32 = 1 << 2;
/// The longest frame the MAC takes: a 1500-byte packet, its header, a VLAN tag, Broadcom's
/// 6-byte tag, the checksum, and 8 bytes of padding, as U-Boot sets it.
const MAX_FRAME_LENGTH: u32 = 1536;
/// The MAC's settle times in its resets, from U-Boot.
const FLUSH_SETTLE_MICROSECONDS: u32 = 10;
const RESET_SETTLE_MICROSECONDS: u32 = 2;

// MDIO, the two-wire bus for the PHY's registers.
const MDIO_CMD: usize = 0xE14;
const MDIO_START_BUSY: u32 = 1 << 29;
const MDIO_READ_FAIL: u32 = 1 << 28;
const MDIO_READ: u32 = 2 << 26;
const MDIO_PHY_SHIFT: u32 = 21;
const MDIO_REGISTER_SHIFT: u32 = 16;
const MDIO_DATA_MASK: u32 = 0xFFFF;
/// A transfer takes about 25 us at the bus's 2.5 MHz; U-Boot gives up after 20 ms.
const MDIO_TIMEOUT_MICROSECONDS: u32 = 20_000;

/// What went wrong talking to the controller or the PHY.
#[derive(Clone, Copy, Debug)]
pub enum Error {
    /// Not GENET v5: the version register's major and minor numbers.
    UnknownVersion(u32, u32),
    /// An MDIO transfer to the PHY never finished.
    MdioTimeout,
    /// The PHY didn't answer a read.
    MdioReadFailed,
    /// Autonegotiation found nothing both ends can do.
    NoCommonMode,
    /// The DMA didn't take the frame.
    SendTimeout,
    /// There's no link to send on.
    NoLink,
}

pub struct Ethernet {
    base: usize,
    phy: u32,
    /// The link the MAC is set up for, once there is one.
    link: Option<Link>,
    transmit: rings::Position,
    receive: rings::Position,
}

impl Ethernet {
    fn read(&self, offset: usize) -> u32 {
        // SAFETY: the caller of `start` vouched for these registers.
        unsafe { read_volatile((self.base + offset) as *const u32) }
    }

    fn write(&self, offset: usize, value: u32) {
        // SAFETY: as in `read`.
        unsafe { write_volatile((self.base + offset) as *mut u32, value) };
    }

    fn modify(&self, offset: usize, clear: u32, set: u32) {
        self.write(offset, self.read(offset) & !clear | set);
    }

    /// Resets the controller, gives it `mac` as its address and sets up its DMA. Nothing is
    /// sent or received until `poll_link` finds a link. `base` must be the controller's
    /// registers, in device memory, and `phy` the PHY's address on its MDIO bus.
    pub fn start(base: usize, mac: MacAddress, phy: u32) -> Result<Self, Error> {
        let mut ethernet = Self { base, phy, link: None, transmit: rings::Position::default(), receive: rings::Position::default() };
        let revision = ethernet.read(SYS_REV_CTRL);
        let major = revision >> REVISION_MAJOR_SHIFT & REVISION_FIELD_MASK;
        if major != MAJOR_FOR_V5 {
            return Err(Error::UnknownVersion(major, revision >> REVISION_MINOR_SHIFT & REVISION_FIELD_MASK));
        }
        ethernet.write(SYS_PORT_CTRL, PORT_MODE_EXT_GPHY);
        ethernet.reset_mac();
        ethernet.write(UMAC_MAC0, u32::from_be_bytes([mac[0], mac[1], mac[2], mac[3]]));
        ethernet.write(UMAC_MAC1, u32::from(u16::from_be_bytes([mac[4], mac[5]])));
        ethernet.stop_dma();
        ethernet.start_transmit_ring();
        ethernet.start_receive_ring();
        Ok(ethernet)
    }

    fn reset_mac(&self) {
        self.modify(SYS_RBUF_FLUSH_CTRL, 0, RBUF_FLUSH);
        wait_microseconds(FLUSH_SETTLE_MICROSECONDS);
        self.write(SYS_RBUF_FLUSH_CTRL, 0);
        wait_microseconds(FLUSH_SETTLE_MICROSECONDS);
        self.write(UMAC_CMD, 0);
        self.write(UMAC_CMD, CMD_SW_RESET | CMD_LCL_LOOP_EN);
        wait_microseconds(RESET_SETTLE_MICROSECONDS);
        self.write(UMAC_CMD, 0);
        self.write(UMAC_MIB_CTRL, MIB_RESET_RX | MIB_RESET_TX | MIB_RESET_RUNT);
        self.write(UMAC_MIB_CTRL, 0);
        self.write(UMAC_MAX_FRAME_LEN, MAX_FRAME_LENGTH);
        self.modify(RBUF_CTRL, 0, RBUF_ALIGN_2B);
        self.write(RBUF_TBUF_SIZE_CTRL, TBUF_SIZE_CTRL_VALUE);
    }



    /// Reads one of the PHY's registers.
    pub fn read_phy(&self, register: u8) -> Result<u16, Error> {
        self.mdio(MDIO_READ | u32::from(register) << MDIO_REGISTER_SHIFT)?;
        let value = self.read(MDIO_CMD);
        if value & MDIO_READ_FAIL != 0 {
            return Err(Error::MdioReadFailed);
        }
        Ok((value & MDIO_DATA_MASK) as u16)
    }

    fn mdio(&self, command: u32) -> Result<(), Error> {
        let command = command | self.phy << MDIO_PHY_SHIFT;
        self.write(MDIO_CMD, command);
        self.write(MDIO_CMD, command | MDIO_START_BUSY);
        let start = microseconds();
        while self.read(MDIO_CMD) & MDIO_START_BUSY != 0 {
            if microseconds().wrapping_sub(start) > MDIO_TIMEOUT_MICROSECONDS {
                return Err(Error::MdioTimeout);
            }
        }
        Ok(())
    }

    /// The PHY's identifier, which names its maker and model.
    pub fn phy_id(&self) -> Result<u32, Error> {
        Ok(u32::from(self.read_phy(phy::ID_HIGH)?) << 16 | u32::from(self.read_phy(phy::ID_LOW)?))
    }

    /// The link as the PHY has it now, without waiting. A new one sets the MAC to the speed
    /// agreed and turns on sending and receiving. `None` while there's none, as with no
    /// cable. The PHY negotiates by itself from power-on, so this doesn't restart that: a
    /// restart takes the link down for about 4 s.
    pub fn poll_link(&mut self) -> Result<Option<Link>, Error> {
        if !self.link_up()? {
            self.link = None;
            return Ok(None);
        }
        if self.link.is_none() {
            let link = phy::resolve(
                self.read_phy(phy::ADVERTISED)?,
                self.read_phy(phy::PARTNER)?,
                self.read_phy(phy::GIGABIT_CONTROL)?,
                self.read_phy(phy::GIGABIT_STATUS)?,
            )
            .ok_or(Error::NoCommonMode)?;
            let speed = match link.speed {
                Speed::Mbps10 => 0,
                Speed::Mbps100 => 1,
                Speed::Mbps1000 => 2,
            };
            self.modify(EXT_RGMII_OOB_CTRL, OOB_DISABLE, RGMII_LINK | RGMII_MODE_EN | ID_MODE_DIS);
            self.write(UMAC_CMD, speed << CMD_SPEED_SHIFT | CMD_TX_EN | CMD_RX_EN);
            self.link = Some(link);
        }
        Ok(self.link)
    }

    /// Whether the link is up and autonegotiation finished. The status register latches
    /// a dropped link until it's read, so it's read twice for how things are now.
    fn link_up(&self) -> Result<bool, Error> {
        self.read_phy(phy::STATUS)?;
        let status = self.read_phy(phy::STATUS)?;
        let wanted = phy::STATUS_LINK_UP | phy::STATUS_AUTONEGOTIATION_DONE;
        Ok(status & wanted == wanted)
    }
}

fn wait_microseconds(duration: u32) {
    let start = microseconds();
    while microseconds().wrapping_sub(start) < duration {}
}
