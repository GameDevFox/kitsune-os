//! Reading the cores from an enumeration ROM.

use broadcom::cores::{find, regions, Region, ARM_CR4, CHIP_COMMON};

/// A component's two entries, for `core` at `revision`.
fn component(core: u16, revision: u8) -> [u32; 2] {
    [0x4bf0_0001 | u32::from(core) << 8, 0x0000_0001 | u32::from(revision) << 24]
}

/// An address entry, of a wrapper if `wrapper`.
fn address(at: u32, wrapper: bool) -> u32 {
    at | 0x5 | if wrapper { 0xc0 } else { 0 }
}

fn rom(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

#[test]
fn lists_each_cores_regions() {
    let [a, b] = component(CHIP_COMMON, 0x2b);
    let [c, d] = component(ARM_CR4, 7);
    let rom = rom(&[a, b, address(0x1800_0000, false), address(0x1810_0000, true), c, d, address(0x1800_2000, false), 0x0000_0003, address(0x1810_2000, true), 0xf]);
    assert_eq!(
        regions(&rom).collect::<Vec<_>>(),
        [
            Region { core: CHIP_COMMON, revision: 0x2b, address: 0x1800_0000, wrapper: false },
            Region { core: CHIP_COMMON, revision: 0x2b, address: 0x1810_0000, wrapper: true },
            Region { core: ARM_CR4, revision: 7, address: 0x1800_2000, wrapper: false },
            Region { core: ARM_CR4, revision: 7, address: 0x1810_2000, wrapper: true },
        ],
        "other entries skipped"
    );
    assert_eq!(find(&rom, ARM_CR4, true).map(|region| region.address), Some(0x1810_2000));
    assert_eq!(find(&rom, 0x812, true), None);
}

#[test]
fn a_core_with_no_regions_doesnt_take_the_next_ones() {
    let [a, b] = component(0x135, 0);
    let [c, d] = component(ARM_CR4, 9);
    let rom = rom(&[a, b, c, d, address(0x1800_2000, false), 0xf]);
    assert_eq!(regions(&rom).collect::<Vec<_>>(), [Region { core: ARM_CR4, revision: 9, address: 0x1800_2000, wrapper: false }]);
}

#[test]
fn a_components_second_entry_is_never_read_as_a_first() {
    // Followed by a lone first entry, the second could pass for a component of its own.
    let [a, b] = component(ARM_CR4, 9);
    let rom = rom(&[a, b, 0x4bf8_0001, address(0x1800_2000, false), 0xf]);
    assert_eq!(regions(&rom).map(|region| region.core).collect::<Vec<_>>(), [ARM_CR4]);
}

#[test]
fn any_type_but_the_cores_own_is_a_wrapper() {
    let [a, b] = component(CHIP_COMMON, 1);
    let rom = rom(&[a, b, 0x1810_0045, 0x1810_1085, 0x1800_0005, 0xf]);
    assert_eq!(regions(&rom).map(|region| region.wrapper).collect::<Vec<_>>(), [true, true, false]);
}

#[test]
fn stops_at_the_end_entry_or_the_rom() {
    let [a, b] = component(CHIP_COMMON, 1);
    let ended = rom(&[a, b, 0xf, address(0x1800_0000, false)]);
    assert_eq!(regions(&ended).count(), 0);
    // A lone first entry isn't a component, and an address cut short isn't read.
    let cut = &rom(&[a, address(0x1800_0000, false), 0x1800_1005])[..10];
    assert_eq!(regions(cut).collect::<Vec<_>>(), [Region { core: 0, revision: 0, address: 0x1800_0000, wrapper: false }]);
}

#[test]
fn reads_the_pis_own_first_entry() {
    // The chip's ROM starts 0x4bf80001: ChipCommon.
    let rom = rom(&[0x4bf8_0001, 0x2b00_0001, 0x1800_0005, 0xf]);
    assert_eq!(regions(&rom).next().map(|region| region.core), Some(CHIP_COMMON));
}
