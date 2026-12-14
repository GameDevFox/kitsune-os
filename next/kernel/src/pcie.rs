//! PCIe, which the USB chip sits behind. For now only a check: bring the link up and say
//! what's on the other end.

use crate::board::{self, pcie::{BarError, LinkError, Pcie}};
use crate::devices;
use crate::usb;
use crate::xhci::{self, DmaMemory, Xhci};

/// The USB chip is the only device: bus 1, device 0, function 0.
const DEVICE_BUS: u8 = 1;
const ROOT_BUS: u8 = 0;
/// Config space: vendor in the low half of word 0, device in the high half, and the
/// class code in the top 24 bits of word 8.
const ID_OFFSET: u16 = 0x0;
const CLASS_OFFSET: u16 = 0x8;
const HALF_SHIFT: u32 = 16;
const HALF_MASK: u32 = 0xFFFF;
const CLASS_SHIFT: u32 = 8;
/// The VL805, by VIA. Its firmware version is in config space, and Linux applies a quirk
/// for hubs below 0x0138C0 (`XHCI_VLI_HUB_TT_QUIRK` in `xhci-pci.c`).
const VIA: u32 = 0x1106;
const VL805: u32 = 0x3483;
const VL805_FIRMWARE_VERSION: u16 = 0x50;
const VL805_HUB_QUIRK_BELOW: u32 = 0x0138C0;
/// Serial bus, USB, xHCI.
const XHCI_CLASS: u32 = 0x0C_0330;
/// What a read gives when no device answers.
const NOTHING_THERE: u32 = 0xFFFF_FFFF;
const MICROSECONDS_PER_MILLISECOND: u32 = 1000;
const BYTES_PER_KILOBYTE: u64 = 1024;
const BYTES_PER_MEGABYTE: u64 = 1024 * 1024;

/// The bridge, if the device tree has one. An optional device, so there's no fallback:
/// QEMU has none here, and touching a missing device is a data abort.
fn pcie() -> Option<Pcie> {
    Some(Pcie::new(devices::pcie()?))
}

fn ids(word: u32) -> (u32, u32) {
    (word & HALF_MASK, word >> HALF_SHIFT)
}

/// Resets the bridge and the device, brings the link up with devices able to reach RAM,
/// asks the firmware to load the USB chip's firmware, as Linux does after every reset,
/// prints what answers, and hands a USB controller on to `xhci::check`.
pub fn check() {
    // Its bridge is about to be reset, and its memory used again.
    usb::stop();
    let Some(pcie) = pcie() else {
        println!("PCIe: no bridge in the device tree, so skipped.");
        return;
    };
    let Some(dma) = devices::pcie_dma() else {
        println!("PCIe: the device tree has no dma-ranges for the bridge, so skipped.");
        return;
    };
    if dma.cpu != 0 {
        println!("PCIe: devices reach RAM from {:#x}, but the bridge can only map from 0, so skipped.", dma.cpu);
        return;
    }
    let took = match pcie.start_link(dma.pci, dma.bytes) {
        Ok(took) => took,
        Err(LinkError::NotRootComplex) => {
            println!("PCIe: the bridge isn't in root complex mode, so it was left alone.");
            return;
        }
        Err(LinkError::BadDmaWindow) => {
            println!("PCIe: devices would reach RAM at PCIe {:#x} for {:#x} bytes, which the bridge can't map.", dma.pci, dma.bytes);
            return;
        }
        Err(LinkError::Down { status }) => {
            println!("PCIe: no link, status {status:#010x}.");
            return;
        }
    };
    let firmware = if board::notify_xhci_reset() { "handled" } else { "NOT handled" };
    println!("PCIe: devices reach RAM at PCIe {:#x}, {} MB, by the device tree.", dma.pci, dma.bytes / BYTES_PER_MEGABYTE);
    let root = pcie.read_config(ROOT_BUS, 0, 0, ID_OFFSET).map(ids);
    let device = pcie.read_config(DEVICE_BUS, 0, 0, ID_OFFSET);
    let class = pcie.read_config(DEVICE_BUS, 0, 0, CLASS_OFFSET).map(|word| word >> CLASS_SHIFT);
    print!("PCIe: link up in {} ms", took / MICROSECONDS_PER_MILLISECOND);
    if let Some((vendor, id)) = root {
        print!(", root complex {vendor:04x}:{id:04x}");
    }
    match (device, class) {
        (Some(NOTHING_THERE), _) | (None, _) => println!(", but nothing answers on bus {DEVICE_BUS}."),
        (Some(word), Some(class)) => {
            let (vendor, id) = ids(word);
            let kind = if class == XHCI_CLASS { ", an xHCI USB controller" } else { "" };
            println!(", and bus {DEVICE_BUS} has {vendor:04x}:{id:04x}, class {class:06x}{kind}. USB firmware request: {firmware}.");
            if (vendor, id) == (VIA, VL805) {
                if let Some(version) = pcie.read_config(DEVICE_BUS, 0, 0, VL805_FIRMWARE_VERSION) {
                    let quirk = if version < VL805_HUB_QUIRK_BELOW { "old enough for Linux's hub quirk" } else { "new enough to skip Linux's hub quirk" };
                    println!("PCIe: the VL805's firmware is version {version:#08x}, {quirk}.");
                }
            }
        }
        (Some(word), None) => println!(", and bus {DEVICE_BUS} has {word:08x}."),
    }
    if class != Some(XHCI_CLASS) {
        return;
    }
    match pcie.map_first_bar(DEVICE_BUS, 0) {
        Ok((address, bytes)) => {
            println!("PCIe: the USB controller's registers, {} KB, at {address:#x}.", bytes / BYTES_PER_KILOBYTE);
            let (physical, uncached, bytes) = board::usb_dma_memory();
            let physical = physical as u64;
            if physical < dma.cpu || physical + bytes as u64 > dma.cpu + dma.bytes {
                println!("PCIe: the USB memory at {physical:#x} is outside what devices can reach, so the controller wasn't started.");
                return;
            }
            if !pcie.enable_bus_master(DEVICE_BUS, 0) {
                println!("PCIe: the USB controller went away before DMA was enabled.");
                return;
            }
            let memory = DmaMemory::new(uncached, physical - dma.cpu + dma.pci, bytes);
            if let Some(running) = xhci::check(&Xhci::new(address), memory) {
                usb::keep(running);
            }
        }
        Err(BarError::NoDevice) => println!("PCIe: the USB controller went away before its registers were mapped."),
        Err(BarError::NotMemory) => println!("PCIe: the USB controller's first BAR is for I/O, which there's no window for."),
        Err(BarError::TooBig { bytes }) => println!("PCIe: the USB controller's first BAR is {bytes:#x} bytes, too big for the window."),
    }
}
