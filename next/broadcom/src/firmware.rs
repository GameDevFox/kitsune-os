//! Loading the firmware into the chip's RAM and starting it, in Plan 9's order: halt the
//! ARM and reset the radio, size the RAM, run on the slow clock, write the firmware piece by
//! piece, each read back, then the settings at the RAM's top, then release the ARM, and wait
//! for the fast clock, which only the running firmware turns on. Function 2, the chip's
//! packets, is ready once it's up.

use sdio::extended::set_block_size;
use sdio::{enable_function, write_byte, Bus};

use crate::backplane::{self, read_u32, write_u32};
use crate::wrapper::{self, CPU_HALT, PHY_CLOCK, PHY_RESET};
use crate::{clock, cores, settings, Error};

/// Where the firmware goes, on the 43455: past the Cortex-R4's own memory, as Plan 9 and
/// `brcmfmac` have it.
pub const RAM_BASE: u32 = 0x19_8000;
// The Cortex-R4's registers that say how many RAM banks it has, and how big each is.
const CR4_CAPABILITIES: u32 = 0x04;
const CR4_BANK_INDEX: u32 = 0x40;
const CR4_BANK_INFO: u32 = 0x44;
const BANK_COUNT_MASK: u32 = 0xf;
const SECOND_BANKS_SHIFT: u32 = 4;
const BANK_UNIT_BYTES: u32 = 8 * 1024;
const BANK_UNITS_MASK: u32 = 0x3f;
// ChipCommon's GPIO pulls, which the Pi doesn't want.
const GPIO_PULL_UP: u32 = 0x58;
const GPIO_PULL_DOWN: u32 = 0x5c;
// The SDIO core's registers: its interrupts, which ones reach the host, and the mailbox
// that tells the firmware which protocol the host speaks.
const SDIO_INTERRUPTS: u32 = 0x20;
const SDIO_INTERRUPT_MASK: u32 = 0x24;
const SDIO_MAILBOX_DATA: u32 = 0x48;
const PROTOCOL_VERSION: u32 = 4 << 16;
const FLOW_CONTROL_CHANGE: u32 = 1 << 5;
const FRAME: u32 = 1 << 6;
const MAILBOX: u32 = 1 << 7;
/// The CCCR's interrupt enables: the master, and functions 1 and 2.
const INTERRUPT_ENABLE: u32 = 0x04;
const INTERRUPTS_ON: u8 = 0b111;
const PACKETS: u32 = 2;
const PACKET_BLOCK_BYTES: u16 = 512;
const WORD_BYTES: u32 = 4;

/// How many RAM banks the Cortex-R4's capabilities say it has, of both kinds.
pub fn banks(capabilities: u32) -> u32 {
    (capabilities & BANK_COUNT_MASK) + (capabilities >> SECOND_BANKS_SHIFT & BANK_COUNT_MASK)
}

/// A bank's size, from its information register.
pub fn bank_bytes(information: u32) -> u32 {
    BANK_UNIT_BYTES * ((information & BANK_UNITS_MASK) + 1)
}

/// The cores the load needs, from the enumeration ROM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip {
    pub arm_registers: u32,
    pub arm_wrapper: u32,
    pub radio_wrapper: u32,
    pub sdio_core: u32,
}

impl Chip {
    pub fn find(rom: &[u8]) -> Option<Self> {
        let at = |core, wrapper| cores::find(rom, core, wrapper).map(|region| region.address);
        Some(Self {
            arm_registers: at(cores::ARM_CR4, false)?,
            arm_wrapper: at(cores::ARM_CR4, true)?,
            radio_wrapper: at(cores::RADIO, true)?,
            sdio_core: at(cores::SDIO, false)?,
        })
    }
}

/// The RAM the firmware goes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ram {
    pub base: u32,
    pub bytes: u32,
}

impl Ram {
    /// Where the RAM ends, and where the settings' length word goes, just before it.
    pub fn top(&self) -> u32 {
        self.base + self.bytes
    }

    fn length_word(&self) -> u32 {
        self.top() - WORD_BYTES
    }
}

/// Halts the ARM, resets the radio, sizes the RAM, and runs the chip on its slow clock,
/// ready for the firmware.
pub fn prepare(bus: &mut dyn Bus, chip: &Chip) -> Result<Ram, Error> {
    wrapper::reset(bus, chip.arm_wrapper, CPU_HALT, CPU_HALT)?;
    wrapper::reset(bus, chip.radio_wrapper, PHY_RESET | PHY_CLOCK, PHY_CLOCK)?;
    let capabilities = read_u32(bus, chip.arm_registers + CR4_CAPABILITIES)?;
    let mut bytes: u32 = 0;
    for bank in 0..banks(capabilities) {
        write_u32(bus, chip.arm_registers + CR4_BANK_INDEX, bank)?;
        bytes = bytes.checked_add(bank_bytes(read_u32(bus, chip.arm_registers + CR4_BANK_INFO)?)).ok_or(Error::TooBig)?;
    }
    let ram = Ram { base: RAM_BASE, bytes };
    clock::start_slow(bus)?;
    write_u32(bus, backplane::CHIP_COMMON + GPIO_PULL_UP, 0)?;
    write_u32(bus, backplane::CHIP_COMMON + GPIO_PULL_DOWN, 0)?;
    clock::request_slow(bus)?;
    // No settings yet, until `finish` says how long they are.
    write_u32(bus, ram.length_word(), 0)?;
    Ok(ram)
}

/// Writes `piece` at `offset` in the RAM, then reads it back into `scratch` to check it.
pub fn write_piece(bus: &mut dyn Bus, ram: &Ram, offset: usize, piece: &[u8], scratch: &mut [u8]) -> Result<(), Error> {
    let back = scratch.get_mut(..piece.len()).ok_or(Error::TooBig)?;
    if offset.checked_add(piece.len()).is_none_or(|end| end > ram.bytes as usize) {
        return Err(Error::TooBig);
    }
    let at = ram.base + offset as u32;
    backplane::write(bus, at, piece)?;
    backplane::read(bus, at, back)?;
    match back.iter().zip(piece).position(|(read, written)| read != written) {
        Some(first) => Err(Error::Mismatch(offset + first)),
        None => Ok(()),
    }
}

/// Writes the condensed `settings` at the RAM's top, with their length after, and starts
/// the ARM at `reset_vector`, the firmware's first word, put at address 0.
pub fn finish(bus: &mut dyn Bus, chip: &Chip, ram: &Ram, settings: &[u8], reset_vector: [u8; 4], scratch: &mut [u8]) -> Result<(), Error> {
    let offset = (ram.bytes as usize).checked_sub(settings.len() + WORD_BYTES as usize).ok_or(Error::TooBig)?;
    write_piece(bus, ram, offset, settings, scratch)?;
    write_u32(bus, ram.length_word(), settings::length_word(settings.len()))?;
    write_u32(bus, chip.sdio_core + SDIO_INTERRUPTS, u32::MAX)?;
    backplane::write(bus, 0, &reset_vector)?;
    wrapper::reset(bus, chip.arm_wrapper, CPU_HALT, 0)
}

/// Waits for the running firmware's fast clock, tells it the protocol, and enables
/// function 2, which carries its packets.
pub fn start(bus: &mut dyn Bus, chip: &Chip) -> Result<(), Error> {
    clock::start_fast(bus)?;
    talk(bus, chip)
}

/// Once the fast clock's held on, by `clock::start_fast` or for a caller that can't wait,
/// `clock::request_fast`, `fast_ready` and `hold_fast`: tells the firmware the protocol, and
/// enables function 2, which carries its packets.
pub fn talk(bus: &mut dyn Bus, chip: &Chip) -> Result<(), Error> {
    write_u32(bus, chip.sdio_core + SDIO_MAILBOX_DATA, PROTOCOL_VERSION)?;
    write_u32(bus, chip.sdio_core + SDIO_INTERRUPT_MASK, FRAME | MAILBOX | FLOW_CONTROL_CHANGE)?;
    set_block_size(bus, PACKETS, PACKET_BLOCK_BYTES)?;
    enable_function(bus, PACKETS)?;
    write_byte(bus, 0, INTERRUPT_ENABLE, INTERRUPTS_ON)?;
    Ok(())
}
