//! The BCM2711's PCIe bridge, which the USB chip sits behind. Register details from
//! Linux's `drivers/pci/controller/pcie-brcmstb.c`. The Pi 4's device tree gives it no
//! reset controllers or clocks, so everything here is registers in its own block.
//!
//! Only what a config read needs: no memory windows, DMA windows or spread-spectrum
//! clocking yet. See "PCIe and the USB chip" in `docs/hardware-notes.md`.

use core::ptr::{read_volatile, write_volatile};

use super::microseconds;

/// Bit 1 holds the bridge in reset, and bit 0 holds PERST#, the device's reset. The
/// firmware leaves both set. Touching the rest of the block while bit 1 is set can hang
/// the bus, so this register always comes first.
const RGR1_SW_INIT_1: usize = 0x9210;
const PERST_ASSERTED: u32 = 1 << 0;
const BRIDGE_IN_RESET: u32 = 1 << 1;

const HARD_DEBUG: usize = 0x4204;
const SERDES_POWERED_DOWN: u32 = 1 << 27;
/// CLKREQ debug, refclk override enable and output, and L1 substates, which Linux clears
/// before releasing PERST#.
const CLKREQ_BITS: u32 = (1 << 1) | (1 << 16) | (1 << 20) | (1 << 21);

const MISC_CTRL: usize = 0x4008;
const RCB_64B_MODE: u32 = 1 << 7;
const RCB_MPS_MODE: u32 = 1 << 10;
const SCB_ACCESS_EN: u32 = 1 << 12;
/// A config read that nothing answers gives all ones, rather than a CPU abort.
const CFG_READ_UR_MODE: u32 = 1 << 13;
/// The burst size field, where 0 means 128 bytes, Linux's choice for the BCM2711.
const MAX_BURST_SIZE: u32 = 0b11 << 20;

const PCIE_STATUS: usize = 0x4068;
const PHY_LINK_UP: u32 = 1 << 4;
const DATA_LINK_ACTIVE: u32 = 1 << 5;
const ROOT_COMPLEX_MODE: u32 = 1 << 7;
const LINK_UP: u32 = PHY_LINK_UP | DATA_LINK_ACTIVE;

/// The root complex's own type 1 header starts at the block's base. Until its secondary
/// bus is 1, nothing routes a request for bus 1, and the device reads as all ones.
const ROOT_BUS_NUMBERS: usize = 0x18;
const PRIMARY_0_SECONDARY_1_SUBORDINATE_1: u32 = 0x0001_0100;

/// Config reads go through a window: the index picks a device, and the data window then
/// holds its first 4 KB of config space.
const CONFIG_INDEX: usize = 0x9000;
const CONFIG_DATA: usize = 0x8000;
const CONFIG_SPACE_BYTES: u16 = 4096;
const ROOT_BUS: u8 = 0;
const BUS_SHIFT: u32 = 20;
const DEVICE_SHIFT: u32 = 15;
const FUNCTION_SHIFT: u32 = 12;
const DEVICES_PER_BUS: u8 = 32;
const FUNCTIONS_PER_DEVICE: u8 = 8;
const WORD_BYTES: u16 = 4;

/// The outbound window: CPU addresses here reach PCIe memory, as the device tree's
/// `ranges` for `pcie0` lays out. The CPU side is fixed by the chip's address map, so
/// it's a constant here, not read from the tree.
const WINDOW_CPU: u64 = 0x6_0000_0000;
const WINDOW_PCIE: u64 = 0xC000_0000;
const WINDOW_BYTES: u64 = 0x4000_0000;
/// The window's 1 GB block in the MMU's map.
pub const WINDOW_BLOCK: usize = (WINDOW_CPU / WINDOW_BYTES) as usize;

/// Window 0's registers, from Linux's `brcm_pcie_set_outbound_win`. Its CPU side is in
/// megabytes, split into 12 low bits in `WIN0_BASE_LIMIT` and the rest in the `_HI`s.
const WIN0_PCIE_LOW: usize = 0x400C;
const WIN0_PCIE_HIGH: usize = 0x4010;
const WIN0_BASE_LIMIT: usize = 0x4070;
const WIN0_BASE_HIGH: usize = 0x4080;
const WIN0_LIMIT_HIGH: usize = 0x4084;
const BYTES_PER_MEGABYTE: u64 = 1 << 20;
const MEGABYTE_LOW_BITS: u32 = 12;
const MEGABYTE_LOW_MASK: u64 = (1 << MEGABYTE_LOW_BITS) - 1;
const BASE_SHIFT: u32 = 4;
const LIMIT_SHIFT: u32 = 20;
const HIGH_MASK: u64 = 0xFF;
const LOW_WORD_MASK: u64 = 0xFFFF_FFFF;
const HIGH_WORD_SHIFT: u32 = 32;

/// Standard config space offsets.
const COMMAND: u16 = 0x04;
const MEMORY_SPACE: u32 = 1 << 1;
const BUS_MASTER: u32 = 1 << 2;
/// The command register is the low half of its word; the high half is status, whose
/// bits clear when written with ones, so writes leave it zero.
const COMMAND_MASK: u32 = 0xFFFF;
const BAR0: u16 = 0x10;
const BAR1: u16 = 0x14;
const BAR_IO: u32 = 1 << 0;
const BAR_TYPE_MASK: u32 = 0b11 << 1;
const BAR_64_BIT: u32 = 0b10 << 1;
const BAR_FLAGS_MASK: u32 = 0xF;
const ALL_ONES: u32 = 0xFFFF_FFFF;
/// A bridge's memory window, in its type 1 header: base in the low half and limit in the
/// high half, each holding address bits 31 to 20 in its bits 15 to 4.
const BRIDGE_MEMORY_WINDOW: u16 = 0x20;
const BRIDGE_WINDOW_SHIFT: u32 = 16;
const BRIDGE_WINDOW_MASK: u64 = 0xFFF0;

/// Inbound windows, where PCIe devices reach RAM: BAR1 to BAR3, each a low and high word,
/// with the low word's bottom 5 bits holding the size. On the BCM2711 Linux uses only
/// BAR2, whose CPU side is hardwired to the start of RAM, and disables the others.
const INBOUND_BAR1: usize = 0x402C;
const INBOUND_BAR2: usize = 0x4034;
const INBOUND_BAR3: usize = 0x403C;
const HIGH_WORD: usize = 4;
const INBOUND_SIZE_MASK: u32 = 0x1F;
/// Sizes encode as log2 minus 15, for 64 KB to 64 GB, in Linux's
/// `brcm_pcie_encode_ibar_size`, as does `MISC_CTRL`'s memory size for SCB0.
const SIZE_LOG2_OFFSET: u32 = 15;
const SMALLEST_WINDOW_LOG2: u32 = 16;
const LARGEST_WINDOW_LOG2: u32 = 36;
const SCB0_SIZE_SHIFT: u32 = 27;
const SCB0_SIZE_MASK: u32 = 0x1F << SCB0_SIZE_SHIFT;
/// Linux refuses an inbound window starting in this range.
const TWO_GB: u64 = 1 << 31;
const FOUR_GB: u64 = 1 << 32;

/// Linux waits 100 to 200 us after each reset step.
const RESET_SETTLE_MICROSECONDS: u32 = 200;
/// The PCIe CEM spec's wait after PERST# before a device must answer.
const AFTER_PERST_MICROSECONDS: u32 = 100_000;
/// Then how much longer Linux gives the link to come up.
const LINK_WAIT_MICROSECONDS: u32 = 100_000;

#[derive(Debug)]
pub enum LinkError {
    /// The bridge isn't a root complex, which Linux treats as misconfigured.
    NotRootComplex,
    /// An inbound window Linux would refuse: not on a multiple of its size, between 2
    /// and 4 GB, or outside the sizes the bridge can hold.
    BadDmaWindow,
    /// No link after the wait, with the status register as it last read.
    Down { status: u32 },
}

/// Why a BAR couldn't be mapped.
pub enum BarError {
    /// No link, or no device at that address.
    NoDevice,
    /// It's an I/O BAR, which this bridge has no window for.
    NotMemory,
    /// Bigger than the window, or unreadable.
    TooBig { bytes: u64 },
}

#[derive(Clone, Copy)]
pub struct Pcie {
    base: usize,
}

fn wait(microseconds_to_wait: u32) {
    let start = microseconds();
    while microseconds().wrapping_sub(start) < microseconds_to_wait {}
}

impl Pcie {
    /// `base` must be the bridge's registers, in device memory.
    pub const fn new(base: usize) -> Self {
        Self { base }
    }

    fn read(&self, offset: usize) -> u32 {
        // SAFETY: the caller of `new` vouched for these registers.
        unsafe { read_volatile((self.base + offset) as *const u32) }
    }

    fn write(&self, offset: usize, value: u32) {
        // SAFETY: as in `read`.
        unsafe { write_volatile((self.base + offset) as *mut u32, value) };
    }

    /// Points window 0 at PCIe memory, as Linux's `brcm_pcie_set_outbound_win` does.
    fn set_outbound_window(&self) {
        self.write(WIN0_PCIE_LOW, (WINDOW_PCIE & LOW_WORD_MASK) as u32);
        self.write(WIN0_PCIE_HIGH, (WINDOW_PCIE >> HIGH_WORD_SHIFT) as u32);
        let base = WINDOW_CPU / BYTES_PER_MEGABYTE;
        let limit = (WINDOW_CPU + WINDOW_BYTES - 1) / BYTES_PER_MEGABYTE;
        let low = ((base & MEGABYTE_LOW_MASK) << BASE_SHIFT) | ((limit & MEGABYTE_LOW_MASK) << LIMIT_SHIFT);
        self.write(WIN0_BASE_LIMIT, low as u32);
        self.write(WIN0_BASE_HIGH, ((base >> MEGABYTE_LOW_BITS) & HIGH_MASK) as u32);
        self.write(WIN0_LIMIT_HIGH, ((limit >> MEGABYTE_LOW_BITS) & HIGH_MASK) as u32);
    }

    fn link_is_up(&self) -> bool {
        self.read(PCIE_STATUS) & LINK_UP == LINK_UP
    }

    /// Lets devices reach RAM from PCIe address `pci`, which is RAM address 0, for at least
    /// `bytes`, as Linux's `brcm_pcie_get_inbound_wins` and `set_inbound_win_registers` do
    /// for the BCM2711: BAR2 only, its size rounded up to a power of two, and the memory
    /// size in `MISC_CTRL` to match.
    fn set_inbound_window(&self, pci: u64, bytes: u64) -> Result<(), LinkError> {
        let size = bytes.checked_next_power_of_two().ok_or(LinkError::BadDmaWindow)?;
        let log2 = size.trailing_zeros();
        let misplaced = pci & (size - 1) != 0 || (TWO_GB < pci && pci < FOUR_GB);
        if misplaced || !(SMALLEST_WINDOW_LOG2..=LARGEST_WINDOW_LOG2).contains(&log2) {
            return Err(LinkError::BadDmaWindow);
        }
        let encoded = log2 - SIZE_LOG2_OFFSET;
        for bar in [INBOUND_BAR1, INBOUND_BAR3] {
            self.write(bar, 0);
            self.write(bar + HIGH_WORD, 0);
        }
        self.write(INBOUND_BAR2, (pci & LOW_WORD_MASK) as u32 & !INBOUND_SIZE_MASK | encoded);
        self.write(INBOUND_BAR2 + HIGH_WORD, (pci >> HIGH_WORD_SHIFT) as u32);
        let misc = self.read(MISC_CTRL) & !SCB0_SIZE_MASK;
        self.write(MISC_CTRL, misc | encoded << SCB0_SIZE_SHIFT);
        Ok(())
    }

    /// Resets the bridge and the device, then brings the link up, as Linux's
    /// `brcm_pcie_setup` and `brcm_pcie_start_link` do, with devices reaching RAM from
    /// PCIe address `dma_pci`, which is RAM address 0, for `dma_bytes`. Returns how long
    /// the link took, in microseconds from releasing PERST#. Safe to repeat: it starts
    /// from reset.
    pub fn start_link(&self, dma_pci: u64, dma_bytes: u64) -> Result<u32, LinkError> {
        self.write(RGR1_SW_INIT_1, self.read(RGR1_SW_INIT_1) | BRIDGE_IN_RESET | PERST_ASSERTED);
        wait(RESET_SETTLE_MICROSECONDS);
        self.write(RGR1_SW_INIT_1, PERST_ASSERTED);

        self.write(HARD_DEBUG, self.read(HARD_DEBUG) & !SERDES_POWERED_DOWN);
        wait(RESET_SETTLE_MICROSECONDS);

        let misc = self.read(MISC_CTRL) & !MAX_BURST_SIZE;
        self.write(MISC_CTRL, misc | SCB_ACCESS_EN | CFG_READ_UR_MODE | RCB_MPS_MODE | RCB_64B_MODE);
        self.set_outbound_window();
        self.set_inbound_window(dma_pci, dma_bytes)?;
        if self.read(PCIE_STATUS) & ROOT_COMPLEX_MODE == 0 {
            return Err(LinkError::NotRootComplex);
        }

        self.write(HARD_DEBUG, self.read(HARD_DEBUG) & !CLKREQ_BITS);
        self.write(RGR1_SW_INIT_1, 0);
        let released = microseconds();
        wait(AFTER_PERST_MICROSECONDS);
        while !self.link_is_up() {
            if microseconds().wrapping_sub(released) > AFTER_PERST_MICROSECONDS + LINK_WAIT_MICROSECONDS {
                return Err(LinkError::Down { status: self.read(PCIE_STATUS) });
            }
        }
        let took = microseconds().wrapping_sub(released);
        self.write(ROOT_BUS_NUMBERS, PRIMARY_0_SECONDARY_1_SUBORDINATE_1);
        Ok(took)
    }

    /// Where a word of a device's config space can be read or written, from the block's
    /// base, or `None` for an address that doesn't exist. Bus 0 is the root complex alone,
    /// at the start of the block, as Linux reads it. Other buses go through the index
    /// window, and need a link, as Linux warns a config access without one is a CPU abort.
    fn config_register(&self, bus: u8, device: u8, function: u8, offset: u16) -> Option<usize> {
        let valid = device < DEVICES_PER_BUS
            && function < FUNCTIONS_PER_DEVICE
            && offset < CONFIG_SPACE_BYTES
            && offset.is_multiple_of(WORD_BYTES);
        if !valid {
            return None;
        }
        if bus == ROOT_BUS {
            return (device == 0 && function == 0).then_some(usize::from(offset));
        }
        if !self.link_is_up() {
            return None;
        }
        let index = u32::from(bus) << BUS_SHIFT | u32::from(device) << DEVICE_SHIFT | u32::from(function) << FUNCTION_SHIFT;
        self.write(CONFIG_INDEX, index);
        Some(CONFIG_DATA + usize::from(offset))
    }

    /// One word of a device's config space, or `None` as `config_register` says. A device
    /// that isn't there reads as all ones.
    pub fn read_config(&self, bus: u8, device: u8, function: u8, offset: u16) -> Option<u32> {
        Some(self.read(self.config_register(bus, device, function, offset)?))
    }

    /// Writes one word of a device's config space. Returns whether there was one.
    fn write_config(&self, bus: u8, device: u8, function: u8, offset: u16, value: u32) -> bool {
        self.config_register(bus, device, function, offset).map(|register| self.write(register, value)).is_some()
    }

    fn set_command(&self, bus: u8, device: u8, bits: u32) -> Option<()> {
        let command = self.read_config(bus, device, 0, COMMAND)? & COMMAND_MASK;
        self.write_config(bus, device, 0, COMMAND, command | bits).then_some(())
    }

    /// Lets a device start its own memory accesses, DMA, as Linux's `pci_set_master` does.
    /// Without it, a controller can run but never reads or writes RAM. Returns whether
    /// the device was there.
    pub fn enable_bus_master(&self, bus: u8, device: u8) -> bool {
        self.set_command(bus, device, BUS_MASTER).is_some()
    }

    /// Gives a device's first BAR an address in the outbound window, opens the root
    /// complex's window onto it, and turns on the device's memory space, as Linux's
    /// generic PCI code does. Returns the CPU address of the BAR's memory and its size.
    /// Needs the link up, so call `start_link` first.
    pub fn map_first_bar(&self, bus: u8, device: u8) -> Result<(usize, u64), BarError> {
        let original = self.read_config(bus, device, 0, BAR0).ok_or(BarError::NoDevice)?;
        if original & BAR_IO != 0 {
            return Err(BarError::NotMemory);
        }
        let wide = original & BAR_TYPE_MASK == BAR_64_BIT;
        // Sizing: write all ones, and the bits that stay zero give the size.
        self.write_config(bus, device, 0, BAR0, ALL_ONES);
        let mut mask = u64::from(self.read_config(bus, device, 0, BAR0).ok_or(BarError::NoDevice)? & !BAR_FLAGS_MASK);
        if wide {
            self.write_config(bus, device, 0, BAR1, ALL_ONES);
            mask |= u64::from(self.read_config(bus, device, 0, BAR1).ok_or(BarError::NoDevice)?) << HIGH_WORD_SHIFT;
        } else {
            mask |= LOW_WORD_MASK << HIGH_WORD_SHIFT;
        }
        let bytes = (!mask).wrapping_add(1);
        if mask == 0 || bytes > WINDOW_BYTES {
            return Err(BarError::TooBig { bytes });
        }
        self.write_config(bus, device, 0, BAR0, (WINDOW_PCIE & LOW_WORD_MASK) as u32 | (original & BAR_FLAGS_MASK));
        if wide {
            self.write_config(bus, device, 0, BAR1, (WINDOW_PCIE >> HIGH_WORD_SHIFT) as u32);
        }

        let window_base = (WINDOW_PCIE >> BRIDGE_WINDOW_SHIFT) & BRIDGE_WINDOW_MASK;
        let window_limit = ((WINDOW_PCIE + bytes - 1) >> BRIDGE_WINDOW_SHIFT) & BRIDGE_WINDOW_MASK;
        let window = (window_limit << BRIDGE_WINDOW_SHIFT | window_base) as u32;
        self.write_config(ROOT_BUS, 0, 0, BRIDGE_MEMORY_WINDOW, window);
        self.set_command(ROOT_BUS, 0, MEMORY_SPACE | BUS_MASTER).ok_or(BarError::NoDevice)?;
        self.set_command(bus, device, MEMORY_SPACE).ok_or(BarError::NoDevice)?;
        Ok((WINDOW_CPU as usize, bytes))
    }
}
