//! The MMU and data cache. Memory is mapped 1:1, apart from a second, uncached view of
//! the first block for anything the GPU also uses, which can't see into the cache, and the
//! very start of memory, which is a program's in user mode rather than the RAM there.

use core::arch::asm;

use crate::board::MemoryType;

const TABLE_ENTRIES: usize = 512;
/// What each entry of the table covers, given the address space set in `TCR`.
const BLOCK_BYTES: u64 = 1 << 30;
/// The first block is split into these, and the first of these into pages.
const SMALL_BLOCK_BYTES: u64 = 1 << 21;
const PAGE_BYTES: u64 = 1 << 12;

/// In a table entry: this is a block rather than a pointer to another table.
const BLOCK: u64 = 0b01;
/// This is a pointer to another table, or in a table of pages, a page.
const TABLE_OR_PAGE: u64 = 0b11;
/// Without this, the first access to the block faults.
const ACCESS_FLAG: u64 = 1 << 10;
const INNER_SHAREABLE: u64 = 0b11 << 8;
/// The kernel can't run what's here.
const KERNEL_EXECUTE_NEVER: u64 = 1 << 53;
/// User mode can't. All the kernel's memory needs this: user mode can run what it can't read.
const USER_EXECUTE_NEVER: u64 = 1 << 54;
const EXECUTE_NEVER: u64 = KERNEL_EXECUTE_NEVER | USER_EXECUTE_NEVER;
/// Who can use it. With neither, only the kernel, to read and write.
const USER_READ_WRITE: u64 = 0b01 << 6;
const USER_READ_ONLY: u64 = 0b11 << 6;
/// Which entry of `MAIR` the block uses.
const ATTRIBUTE_NORMAL: u64 = 0 << 2;
const ATTRIBUTE_DEVICE: u64 = 1 << 2;
const ATTRIBUTE_UNCACHED: u64 = 2 << 2;

/// Entry 0 is Normal, cached as write-back. Entry 1 is Device. Entry 2 is Normal, uncached.
const MAIR: u64 = 0x44_00_FF;
/// Physical addresses up to 36 bits, 64 GB. The default, 0, is 32 bits, which made the
/// PCIe window at 24 GB an address size fault. The Cortex-A72 allows up to 40.
const PHYSICAL_36_BITS: u64 = 0b001 << 32;
/// 39-bit addresses starting at level 1, 4 KB pages, walks cached, no TTBR1, and 36-bit
/// physical addresses.
const TCR: u64 = 25 | (0b01 << 8) | (0b01 << 10) | (0b11 << 12) | (1 << 23) | PHYSICAL_36_BITS;
const SCTLR_MMU_AND_DATA_CACHE: u64 = (1 << 0) | (1 << 2);

#[repr(C, align(4096))]
struct Table([u64; TABLE_ENTRIES]);

static mut TABLE: Table = Table([0; TABLE_ENTRIES]);
static mut FIRST_BLOCK: Table = Table([0; TABLE_ENTRIES]);
static mut FIRST_PAGES: Table = Table([0; TABLE_ENTRIES]);

/// Some memory for user mode.
#[derive(Clone, Copy)]
pub struct UserAccess {
    /// Where user mode sees it, and where it is in RAM, both at the start of a page.
    pub address: u64,
    pub physical: u64,
    /// Whole pages.
    pub bytes: u64,
    /// To run and read, rather than to read and write.
    pub code: bool,
}

/// Everything user mode can use, all below `end`, where nothing else is mapped. That must be
/// within the first 2 MB, and clear of the kernel and its stack.
pub struct UserMemory<const AREAS: usize> {
    pub end: u64,
    pub areas: [UserAccess; AREAS],
}

/// An entry with nothing set is invalid, so using its block faults.
const INVALID: u64 = 0;

/// Ordinary memory of the kernel's.
const KERNEL_MEMORY: u64 = ATTRIBUTE_NORMAL | INNER_SHAREABLE | USER_EXECUTE_NEVER;

/// The entry for the page at `address`, in the first small block.
fn page_entry<const AREAS: usize>(address: u64, user: &UserMemory<AREAS>) -> u64 {
    if address >= user.end {
        return address | TABLE_OR_PAGE | ACCESS_FLAG | KERNEL_MEMORY;
    }
    let Some(area) = user.areas.iter().find(|area| (area.address..area.address + area.bytes).contains(&address)) else { return INVALID };
    let access = if area.code { USER_READ_ONLY | KERNEL_EXECUTE_NEVER } else { USER_READ_WRITE | EXECUTE_NEVER };
    (area.physical + address - area.address) | TABLE_OR_PAGE | ACCESS_FLAG | ATTRIBUTE_NORMAL | INNER_SHAREABLE | access
}

fn block_entry(index: usize, memory: MemoryType) -> u64 {
    let own_address = index as u64 * BLOCK_BYTES;
    let (address, flags) = match memory {
        MemoryType::Unmapped => return INVALID,
        MemoryType::Normal => (own_address, KERNEL_MEMORY),
        MemoryType::UncachedFirstBlock => (0, ATTRIBUTE_UNCACHED | INNER_SHAREABLE | EXECUTE_NEVER),
        MemoryType::Device => (own_address, ATTRIBUTE_DEVICE | EXECUTE_NEVER),
    };
    address | BLOCK | ACCESS_FLAG | flags
}

/// Turns on the MMU and data cache, with the first blocks of memory mapped as `map`
/// says, and everything after them left unmapped, so that using it faults. The first must be
/// `Normal`, and starts with what's `user`'s.
pub fn enable<const AREAS: usize>(map: &[MemoryType], user: &UserMemory<AREAS>) {
    // SAFETY: this core is the only thing running, nothing else uses the table, and
    // the code running now stays at the same address when the MMU turns on, as long
    // as `map` covers it. The barriers put the table in RAM before the MMU reads it.
    unsafe {
        let table = &raw mut TABLE;
        for (index, memory) in map.iter().enumerate() {
            (*table).0[index] = block_entry(index, *memory);
        }
        let first_block = &raw mut FIRST_BLOCK;
        let first_pages = &raw mut FIRST_PAGES;
        for index in 0..TABLE_ENTRIES {
            (*first_block).0[index] = (index as u64 * SMALL_BLOCK_BYTES) | BLOCK | ACCESS_FLAG | KERNEL_MEMORY;
            (*first_pages).0[index] = page_entry(index as u64 * PAGE_BYTES, user);
        }
        (*first_block).0[0] = first_pages as usize as u64 | TABLE_OR_PAGE;
        (*table).0[0] = first_block as usize as u64 | TABLE_OR_PAGE;
        asm!(
            "dsb sy",
            "msr mair_el1, {mair}",
            "msr tcr_el1, {tcr}",
            "msr ttbr0_el1, {table}",
            "isb",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            "mrs {value}, sctlr_el1",
            "orr {value}, {value}, {mmu}",
            "msr sctlr_el1, {value}",
            "isb",
            mair = in(reg) MAIR,
            tcr = in(reg) TCR,
            table = in(reg) table as usize as u64,
            mmu = in(reg) SCTLR_MMU_AND_DATA_CACHE,
            value = out(reg) _,
            options(nostack),
        );
    }
}
