//! The Wi-Fi chip's SD controller, `mmcnr` in the device tree: an Arasan SDHCI, which the
//! firmware leaves reset and unclocked, unlike the card's. This sets it up and sends the
//! commands the `sdio` crate decides on, by polling, a 32-bit access at a time, as the
//! card's `sd.rs` does. Linux's `bcm2835-mmc` shows the quirk that matters: this Arasan can
//! lose a register write that comes within two SD clock cycles of the one before, so each
//! write waits that long after.

use core::ptr::{read_volatile, write_volatile};

use sdio::{Bus, Command, Data, Error, Response};

use super::microseconds;

const BLOCK_SIZE_COUNT: usize = 0x04;
const ARGUMENT: usize = 0x08;
const COMMAND: usize = 0x0C;
const RESPONSE0: usize = 0x10;
const DATA_PORT: usize = 0x20;
const PRESENT_STATE: usize = 0x24;
const HOST_CONTROL: usize = 0x28;
const CLOCK_CONTROL: usize = 0x2C;
const INTERRUPT_STATUS: usize = 0x30;
const INTERRUPT_ENABLE: usize = 0x34;
const INTERRUPT_SIGNAL: usize = 0x38;

/// In `PRESENT_STATE`: a command is still going.
const COMMAND_INHIBIT: u32 = 1 << 0;
/// In `HOST_CONTROL`'s power byte: bus power on, at 3.3 V.
const POWER_3V3: u32 = 0b1111 << 8;
/// In `HOST_CONTROL`: all 4 data lines.
const FOUR_BIT_DATA: u32 = 1 << 1;
/// In `BLOCK_SIZE_COUNT`, where the count starts.
const BLOCK_COUNT_SHIFT: u32 = 16;
const WORD_BYTES: usize = 4;
// In `CLOCK_CONTROL`.
const INTERNAL_CLOCK: u32 = 1 << 0;
const CLOCK_STABLE: u32 = 1 << 1;
const SD_CLOCK: u32 = 1 << 2;
/// The longest data timeout, as the base clock times 2 to the 27.
const DATA_TIMEOUT: u32 = 0xE << 16;
const RESET_ALL: u32 = 1 << 24;
const RESET_COMMAND: u32 = 1 << 25;
// In `INTERRUPT_STATUS`.
const COMMAND_COMPLETE: u32 = 1 << 0;
const TRANSFER_COMPLETE: u32 = 1 << 1;
const BUFFER_WRITE_READY: u32 = 1 << 4;
const BUFFER_READ_READY: u32 = 1 << 5;
const ANY_ERROR: u32 = 1 << 15;
const ALL: u32 = 0xFFFF_FFFF;

/// The clock to start a card at, as the SD spec has it.
pub const STARTING_HZ: u32 = 400_000;
/// The SD spec's default speed, which every card can run at once it's selected.
pub const DEFAULT_SPEED_HZ: u32 = 25_000_000;
/// Writes wait this many SD clock cycles after them, and one microsecond more.
const WRITE_CYCLES: u32 = 2;
const MICROSECONDS_PER_SECOND: u32 = 1_000_000;
/// For a reset, the clock to settle, or a command to finish.
const TIMEOUT_MICROSECONDS: u32 = 100_000;
/// The card's clock running before the first command, which needs 74 cycles.
const SETTLE_MICROSECONDS: u32 = 1_000;

pub struct Controller {
    base: usize,
    /// The SD clock's rate, for how long each write waits.
    clock_hz: u32,
}

/// Why setting the controller up failed.
#[derive(Clone, Copy, Debug)]
pub enum SetupError {
    /// A reset never finished.
    Reset,
    /// The internal clock never became stable.
    Clock,
}

fn wait(time: u32) {
    let start = microseconds();
    while microseconds().wrapping_sub(start) < time {}
}

impl Controller {
    /// The controller at `base`, which must be the Wi-Fi's SD controller, in device memory.
    pub const fn new(base: usize) -> Self {
        Self { base, clock_hz: STARTING_HZ }
    }

    fn read(&self, offset: usize) -> u32 {
        // SAFETY: a register of the controller the caller of `new` vouched for.
        unsafe { read_volatile((self.base + offset) as *const u32) }
    }

    fn write(&self, offset: usize, value: u32) {
        // SAFETY: as in `read`.
        unsafe { write_volatile((self.base + offset) as *mut u32, value) };
        wait((WRITE_CYCLES * MICROSECONDS_PER_SECOND).div_ceil(self.clock_hz) + 1);
    }

    /// Waits until `test` is true of the register at `offset`, or the time's up.
    fn wait_until(&self, offset: usize, test: impl Fn(u32) -> bool) -> Result<u32, u32> {
        let start = microseconds();
        loop {
            let value = self.read(offset);
            if test(value) {
                return Ok(value);
            }
            if microseconds().wrapping_sub(start) > TIMEOUT_MICROSECONDS {
                return Err(value);
            }
        }
    }

    /// Resets the controller, powers the card's bus at 3.3 V, and starts its clock at
    /// `STARTING_HZ` from `base_hz`, the firmware's EMMC clock. Interrupts are only
    /// polled, never signalled.
    pub fn set_up(&mut self, base_hz: u32) -> Result<u32, SetupError> {
        self.clock_hz = STARTING_HZ;
        self.write(CLOCK_CONTROL, RESET_ALL);
        self.wait_until(CLOCK_CONTROL, |value| value & RESET_ALL == 0).map_err(|_| SetupError::Reset)?;
        self.write(HOST_CONTROL, POWER_3V3);
        let rate = self.set_clock(base_hz, STARTING_HZ)?;
        self.write(INTERRUPT_ENABLE, ALL);
        self.write(INTERRUPT_SIGNAL, 0);
        wait(SETTLE_MICROSECONDS);
        Ok(rate)
    }

    /// Runs the card's clock at most `wanted_hz` from `base_hz`, stopping it while the
    /// divider changes, as SDHCI asks. Returns the rate it runs at.
    pub fn set_clock(&mut self, base_hz: u32, wanted_hz: u32) -> Result<u32, SetupError> {
        let (divider, rate) = sdio::divider(base_hz, wanted_hz);
        let clock = DATA_TIMEOUT | sdio::divider_bits(divider) | INTERNAL_CLOCK;
        self.write(CLOCK_CONTROL, self.read(CLOCK_CONTROL) & !SD_CLOCK);
        self.write(CLOCK_CONTROL, clock);
        self.wait_until(CLOCK_CONTROL, |value| value & CLOCK_STABLE != 0).map_err(|_| SetupError::Clock)?;
        self.write(CLOCK_CONTROL, clock | SD_CLOCK);
        // Each write's wait is still the slower clock's until here, which is the safe way.
        self.clock_hz = rate;
        Ok(rate)
    }

    /// Has the controller use all 4 data lines, as the card must be told to as well.
    pub fn use_four_bits(&self) {
        self.write(HOST_CONTROL, self.read(HOST_CONTROL) | FOUR_BIT_DATA);
    }

    /// After an error, the command line's reset, so the next can go.
    fn recover(&self, status: u32) -> u32 {
        self.write(INTERRUPT_STATUS, ALL);
        self.write(CLOCK_CONTROL, self.read(CLOCK_CONTROL) | RESET_COMMAND);
        let _ = self.wait_until(CLOCK_CONTROL, |value| value & RESET_COMMAND == 0);
        status
    }

    /// Waits for `flag` in the interrupt status, then clears it.
    fn wait_for(&self, flag: u32) -> Result<(), Error> {
        match self.wait_until(INTERRUPT_STATUS, |status| status & (flag | ANY_ERROR) != 0) {
            Ok(status) if status & ANY_ERROR != 0 => Err(Error::Failed(self.recover(status))),
            Ok(_) => {
                self.write(INTERRUPT_STATUS, flag);
                Ok(())
            }
            Err(status) => Err(Error::TimedOut(self.recover(status))),
        }
    }
}

impl Bus for Controller {
    fn send(&mut self, command: Command, argument: u32) -> Result<u32, Error> {
        self.wait_until(PRESENT_STATE, |state| state & COMMAND_INHIBIT == 0).map_err(|state| Error::TimedOut(self.recover(state)))?;
        self.write(INTERRUPT_STATUS, ALL);
        self.write(ARGUMENT, argument);
        self.write(COMMAND, command.word());
        self.wait_for(COMMAND_COMPLETE)?;
        if command.response == Response::Busy {
            self.wait_for(TRANSFER_COMPLETE)?;
        }
        Ok(self.read(RESPONSE0))
    }

    fn send_data(&mut self, command: Command, argument: u32, mut data: Data, block_bytes: usize, blocks: u32) -> Result<u32, Error> {
        self.wait_until(PRESENT_STATE, |state| state & COMMAND_INHIBIT == 0).map_err(|state| Error::TimedOut(self.recover(state)))?;
        self.write(INTERRUPT_STATUS, ALL);
        self.write(BLOCK_SIZE_COUNT, block_bytes as u32 | blocks << BLOCK_COUNT_SHIFT);
        self.write(ARGUMENT, argument);
        let read = matches!(data, Data::Read(_));
        self.write(COMMAND, command.data_word(read, blocks));
        self.wait_for(COMMAND_COMPLETE)?;
        let answer = self.read(RESPONSE0);
        let blocks = blocks as usize;
        for block in 0..blocks {
            let range = block * block_bytes..(block + 1) * block_bytes;
            match &mut data {
                Data::Read(buffer) => {
                    self.wait_for(BUFFER_READ_READY)?;
                    for word in buffer[range].chunks_mut(WORD_BYTES) {
                        let bytes = self.read(DATA_PORT).to_le_bytes();
                        word.copy_from_slice(&bytes[..word.len()]);
                    }
                }
                Data::Write(bytes) => {
                    self.wait_for(BUFFER_WRITE_READY)?;
                    for word in bytes[range].chunks(WORD_BYTES) {
                        let mut padded = [0; WORD_BYTES];
                        padded[..word.len()].copy_from_slice(word);
                        self.write(DATA_PORT, u32::from_le_bytes(padded));
                    }
                }
            }
        }
        self.wait_for(TRANSFER_COMPLETE)?;
        Ok(answer)
    }

    fn wait_microseconds(&mut self, microseconds: u32) {
        wait(microseconds);
    }
}
