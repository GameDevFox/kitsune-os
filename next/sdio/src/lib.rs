//! SD commands as an SDHCI controller takes them, and bringing up an SDIO card, such as the
//! Pi's Wi-Fi chip, whose own side is the `broadcom` crate, through any controller that can
//! send one: `Bus` is the kernel's, so
//! everything here is tested on the host. The steps follow the SD Association's Simplified
//! SDIO spec, in the order Plan 9's `ether4330` takes them, the smallest driver for this chip.
//! The card's own controller, which needs CMD8 and ACMD41 in place of CMD5, can share the
//! commands.
#![cfg_attr(not(test), no_std)]

pub mod cis;
pub mod extended;

/// How a command's answer comes back, as SDHCI's command register says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Response {
    None,
    /// 136 bits, as CMD2's.
    Long,
    /// 48 bits; `checked` if its CRC and index can be checked, as R4's can't.
    Short { checked: bool },
    /// 48 bits, then the card busy for a while, as R1b.
    Busy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    pub index: u8,
    pub response: Response,
}

pub const GO_IDLE_STATE: Command = Command { index: 0, response: Response::None };
/// CMD3: the card picks an address, its RCA, in R6.
pub const SEND_RELATIVE_ADDR: Command = Command { index: 3, response: Response::Short { checked: true } };
/// CMD5: an SDIO card's operating conditions, in R4, which has no CRC.
pub const IO_SEND_OP_COND: Command = Command { index: 5, response: Response::Short { checked: false } };
pub const SELECT_CARD: Command = Command { index: 7, response: Response::Busy };
/// CMD52: one byte read or written, answered in R5.
pub const IO_RW_DIRECT: Command = Command { index: 52, response: Response::Short { checked: true } };

// SDHCI's command register, the top half of the 32-bit word at 0x0C, over the transfer mode.
const INDEX_SHIFT: u32 = 24;
const INDEX_CHECK: u32 = 1 << 20;
const CRC_CHECK: u32 = 1 << 19;
const RESPONSE_LONG: u32 = 0b01 << 16;
const RESPONSE_SHORT: u32 = 0b10 << 16;
const RESPONSE_BUSY: u32 = 0b11 << 16;

impl Command {
    /// The word to write at SDHCI's 0x0C, the command over a transfer mode of 0, for a
    /// command without data. Written whole, as this chip's controllers need 32-bit writes.
    pub fn word(self) -> u32 {
        let response = match self.response {
            Response::None => 0,
            Response::Long => RESPONSE_LONG | CRC_CHECK,
            Response::Short { checked: false } => RESPONSE_SHORT,
            Response::Short { checked: true } => RESPONSE_SHORT | CRC_CHECK | INDEX_CHECK,
            Response::Busy => RESPONSE_BUSY | CRC_CHECK | INDEX_CHECK,
        };
        u32::from(self.index) << INDEX_SHIFT | response
    }
}

// The transfer mode, the command register's low half: blocks counted, a read rather than
// a write, more than one block; and data going with the command at all.
const BLOCK_COUNT_ENABLE: u32 = 1 << 1;
const READ_DIRECTION: u32 = 1 << 4;
const MULTIPLE_BLOCKS: u32 = 1 << 5;
const DATA_PRESENT: u32 = 1 << 21;

impl Command {
    /// The word to write at 0x0C for a command moving `blocks` blocks of data, read from
    /// the card or written to it.
    pub fn data_word(self, read: bool, blocks: u32) -> u32 {
        let direction = if read { READ_DIRECTION } else { 0 };
        let many = if blocks > 1 { MULTIPLE_BLOCKS | BLOCK_COUNT_ENABLE } else { 0 };
        self.word() | DATA_PRESENT | direction | many
    }
}

/// SDHCI 3.0's clock divider, 10 bits, which divides the base clock by twice it.
const MOST_DIVIDER: u32 = (1 << 10) - 1;
const DIVIDER_LOW_SHIFT: u32 = 8;
const DIVIDER_HIGH_SHIFT: u32 = 6;
const DIVIDER_LOW_BITS: u32 = 8;
const DIVIDER_LOW_MASK: u32 = 0xff;
const DIVIDER_HIGH_MASK: u32 = 0b11;

/// The divider for a clock of at most `wanted` from `base`, both in Hz, and the clock it
/// gives. 0 is the base clock undivided.
pub fn divider(base: u32, wanted: u32) -> (u32, u32) {
    if wanted >= base {
        return (0, base);
    }
    let divider = base.div_ceil(2 * wanted.max(1)).min(MOST_DIVIDER);
    (divider, base / (2 * divider))
}

/// The divider's bits in SDHCI's clock control register, its low 8 bits then its top 2.
pub fn divider_bits(divider: u32) -> u32 {
    (divider & DIVIDER_LOW_MASK) << DIVIDER_LOW_SHIFT | (divider >> DIVIDER_LOW_BITS & DIVIDER_HIGH_MASK) << DIVIDER_HIGH_SHIFT
}

/// Why a command, or bringing the card up, failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The controller didn't finish in time, with its interrupt status.
    TimedOut(u32),
    /// The controller reported an error, with its interrupt status.
    Failed(u32),
    /// CMD5 never said the card was ready, with its last answer.
    NeverReady(u32),
    /// A CMD52's answer had error flags, these.
    Flags(u8),
    /// The card has no I/O functions, so it isn't an SDIO card.
    NoFunctions,
    /// A function, this one, never said it was ready once enabled.
    NotReady(u32),
}

/// Data going with a command, and which way.
pub enum Data<'a> {
    Read(&'a mut [u8]),
    Write(&'a [u8]),
}

/// A controller that can send a command: the kernel's, or a test's.
pub trait Bus {
    /// Sends `command` with `argument`, returning the first 32 bits of its answer.
    fn send(&mut self, command: Command, argument: u32) -> Result<u32, Error>;
    /// Sends `command` with `argument`, moving `data` as `blocks` blocks of `block_bytes`
    /// each, which `data` is exactly as long as.
    fn send_data(&mut self, command: Command, argument: u32, data: Data, block_bytes: usize, blocks: u32) -> Result<u32, Error>;
    fn wait_microseconds(&mut self, microseconds: u32);
}

// R4, CMD5's answer.
const READY: u32 = 1 << 31;
const FUNCTIONS_SHIFT: u32 = 28;
const FUNCTIONS_MASK: u32 = 0b111;
/// The voltages a card works at, in R4; Plan 9 asks for 3.2 to 3.4 V, the Pi's.
pub const VOLTAGE_WINDOW: u32 = 0b11 << 20;
/// How many times CMD5 is asked, and how long between: a card has a second to be ready.
const MOST_READY_TRIES: usize = 100;
const READY_WAIT_MICROSECONDS: u32 = 10_000;
const RCA_SHIFT: u32 = 16;

/// A card brought up and selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    /// Its relative address, which selecting it needs.
    pub rca: u16,
    /// How many I/O functions it has, besides function 0, the common one.
    pub functions: u32,
}

/// Brings an SDIO card from power on to selected: CMD0, CMD5 until it's ready, CMD3 for
/// its address, then CMD7.
pub fn bring_up(bus: &mut dyn Bus) -> Result<Card, Error> {
    bus.send(GO_IDLE_STATE, 0)?;
    let first = bus.send(IO_SEND_OP_COND, 0)?;
    if first >> FUNCTIONS_SHIFT & FUNCTIONS_MASK == 0 {
        return Err(Error::NoFunctions);
    }
    let mut conditions = first;
    let mut tries = 0;
    while conditions & READY == 0 {
        if tries == MOST_READY_TRIES {
            return Err(Error::NeverReady(conditions));
        }
        tries += 1;
        bus.wait_microseconds(READY_WAIT_MICROSECONDS);
        conditions = bus.send(IO_SEND_OP_COND, VOLTAGE_WINDOW)?;
    }
    let rca = (bus.send(SEND_RELATIVE_ADDR, 0)? >> RCA_SHIFT) as u16;
    bus.send(SELECT_CARD, u32::from(rca) << RCA_SHIFT)?;
    Ok(Card { rca, functions: conditions >> FUNCTIONS_SHIFT & FUNCTIONS_MASK })
}

// CMD52's argument, and R5.
pub(crate) const WRITE: u32 = 1 << 31;
pub(crate) const FUNCTION_SHIFT: u32 = 28;
pub(crate) const ADDRESS_SHIFT: u32 = 9;
pub(crate) const ADDRESS_MASK: u32 = (1 << 17) - 1;
pub(crate) const FLAGS_SHIFT: u32 = 8;
/// R5's flags that mean it went wrong: a CRC error, an illegal command, a general error,
/// a bad function number and an address out of range. The others say the card's state.
pub(crate) const ERROR_FLAGS: u8 = 0b1100_1011;
pub(crate) const BYTE_MASK: u32 = 0xff;

/// CMD52's argument for one byte of `function` at `address`, written if `value` is some.
pub fn direct_argument(function: u32, address: u32, value: Option<u8>) -> u32 {
    let write = value.map_or(0, |value| WRITE | u32::from(value));
    write | function << FUNCTION_SHIFT | (address & ADDRESS_MASK) << ADDRESS_SHIFT
}

fn direct(bus: &mut dyn Bus, argument: u32) -> Result<u8, Error> {
    let answer = bus.send(IO_RW_DIRECT, argument)?;
    let flags = (answer >> FLAGS_SHIFT & BYTE_MASK) as u8;
    if flags & ERROR_FLAGS != 0 {
        return Err(Error::Flags(flags));
    }
    Ok((answer & BYTE_MASK) as u8)
}

/// Reads one byte of `function`'s space at `address`, by CMD52.
pub fn read_byte(bus: &mut dyn Bus, function: u32, address: u32) -> Result<u8, Error> {
    direct(bus, direct_argument(function, address, None))
}

/// Writes one, returning what the card reads back there, as CMD52 does.
pub fn write_byte(bus: &mut dyn Bus, function: u32, address: u32, value: u8) -> Result<u8, Error> {
    direct(bus, direct_argument(function, address, Some(value)))
}

// The CCCR's function enables, and each function's ready bit, a bit a function.
const IO_ENABLE: u32 = 0x02;
const IO_READY: u32 = 0x03;
/// How many times a function's readiness is asked, and how long between: Plan 9's second.
const MOST_ENABLE_TRIES: usize = 100;
const ENABLE_WAIT_MICROSECONDS: u32 = 10_000;

/// Enables I/O function `function`, keeping the others as they are, and waits for it to
/// say it's ready.
pub fn enable_function(bus: &mut dyn Bus, function: u32) -> Result<(), Error> {
    let bit = 1 << function;
    let enabled = read_byte(bus, 0, IO_ENABLE)?;
    write_byte(bus, 0, IO_ENABLE, enabled | bit)?;
    for _ in 0..MOST_ENABLE_TRIES {
        if read_byte(bus, 0, IO_READY)? & bit != 0 {
            return Ok(());
        }
        bus.wait_microseconds(ENABLE_WAIT_MICROSECONDS);
    }
    Err(Error::NotReady(function))
}
