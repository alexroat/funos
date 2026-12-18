//! Minimal x86_64 PCI configuration scan for QEMU virtio devices.
//!
//! The QEMU `pc` machine's firmware (SeaBIOS) assigns BARs before direct
//! kernel boot. The kernel reads the assigned modern virtio BAR and the
//! vendor-specific capability offsets; it does not assign BARs itself. The
//! user-space display/input services program the transport through the mapped
//! BAR. Interrupt delivery is not implemented in this slice: the services use
//! the polling virtio-pci transport.

use core::arch::asm;

use funos_abi::{BootInfo, DeviceInfo, DeviceKind};

const PCI_CONFIG_ADDRESS: u16 = 0x0cf8;
const PCI_CONFIG_DATA: u16 = 0x0cfc;
const VIRTIO_VENDOR: u16 = 0x1af4;
const PCI_COMMAND: u8 = 0x04;
const PCI_CAPABILITIES_POINTER: u8 = 0x34;
const PCI_INTERRUPT_LINE: u8 = 0x3c;

fn outl(port: u16, value: u32) {
    // SAFETY: PCI configuration mechanism #1 uses ports 0xcf8/0xcfc in ring 0.
    unsafe {
        asm!("out dx, eax", in("dx") port, in("eax") value, options(nomem, nostack, preserves_flags));
    }
}

fn inl(port: u16) -> u32 {
    let value: u32;
    // SAFETY: same PCI configuration port contract as outl.
    unsafe {
        asm!("in eax, dx", in("dx") port, out("eax") value, options(nomem, nostack, preserves_flags));
    }
    value
}

fn address(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    0x8000_0000
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset & 0xfc) as u32)
}

fn read32(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    outl(PCI_CONFIG_ADDRESS, address(bus, device, function, offset));
    inl(PCI_CONFIG_DATA)
}

fn write32(bus: u8, device: u8, function: u8, offset: u8, value: u32) {
    outl(PCI_CONFIG_ADDRESS, address(bus, device, function, offset));
    outl(PCI_CONFIG_DATA, value);
}

fn read16(bus: u8, device: u8, function: u8, offset: u8) -> u16 {
    let value = read32(bus, device, function, offset);
    (value >> ((offset & 2) * 8)) as u16
}

fn read8(bus: u8, device: u8, function: u8, offset: u8) -> u8 {
    let value = read32(bus, device, function, offset);
    (value >> ((offset & 3) * 8)) as u8
}

fn write16(bus: u8, device: u8, function: u8, offset: u8, value: u16) {
    let aligned = offset & !3;
    let shift = (offset & 2) * 8;
    let old = read32(bus, device, function, aligned);
    let new = (old & !(0xffffu32 << shift)) | ((value as u32) << shift);
    write32(bus, device, function, aligned, new);
}

#[derive(Clone, Copy)]
struct VirtioCaps {
    bar: u8,
    common: Option<(u32, u32)>,
    isr: Option<(u32, u32)>,
    device: Option<(u32, u32)>,
    notify: Option<(u32, u32, u32)>,
}

fn parse_caps(bus: u8, device: u8, function: u8) -> Option<VirtioCaps> {
    let status = read16(bus, device, function, 0x06);
    if status & 0x10 == 0 {
        crate::console::print(format_args!("funos: pci caps status={:#x}\n", status));
        return None;
    }
    let mut pointer = read8(bus, device, function, PCI_CAPABILITIES_POINTER) & !3;
    crate::console::print(format_args!("funos: pci caps ptr={:#x}\n", pointer));
    let mut caps = VirtioCaps {
        bar: 0,
        common: None,
        isr: None,
        device: None,
        notify: None,
    };
    let mut guard = 0usize;
    while pointer != 0 && guard < 48 {
        let id = read8(bus, device, function, pointer);
        let next = read8(bus, device, function, pointer + 1) & !3;
        if id == 0x09 {
            let cap_type = read8(bus, device, function, pointer + 3);
            let bar = read8(bus, device, function, pointer + 4);
            let offset = read32(bus, device, function, pointer + 8);
            let length = read32(bus, device, function, pointer + 12);
            if bar == 4 {
                caps.bar = bar;
                match cap_type {
                    1 => caps.common = Some((offset, length)),
                    2 => {
                        let multiplier = read32(bus, device, function, pointer + 16);
                        caps.notify = Some((offset, length, multiplier));
                    }
                    3 => caps.isr = Some((offset, length)),
                    4 => caps.device = Some((offset, length)),
                    _ => {}
                }
            }
        }
        if next == pointer {
            break;
        }
        pointer = next;
        guard += 1;
    }
    if caps.common.is_some() && caps.isr.is_some() && caps.device.is_some() && caps.notify.is_some()
    {
        Some(caps)
    } else {
        None
    }
}

fn virtio_device_id(device: u16) -> Option<u32> {
    match device {
        0x1050 | 0x1010 => Some(16),
        0x1052 | 0x1012 => Some(18),
        _ => None,
    }
}

/// Scan PCI buses and append firmware-assigned modern virtio-gpu/input devices
/// to the boot device table. Only the modern BAR4 transport is accepted.
pub fn discover(info: &mut BootInfo) {
    let mut bus = 0u16;
    while bus < 256 {
        let bus_index = bus as u8;
        let mut device = 0u8;
        while device < 32 {
            let vendor = read16(bus_index, device, 0, 0);
            if vendor == 0xffff {
                device += 1;
                continue;
            }
            let header = read8(bus_index, device, 0, 0x0e);
            let functions = if header & 0x80 != 0 { 8 } else { 1 };
            let mut function = 0u8;
            while function < functions {
                if read16(bus_index, device, function, 0) == VIRTIO_VENDOR {
                    let pci_device = read16(bus_index, device, function, 2);
                    if let Some(device_id) = virtio_device_id(pci_device) {
                        let caps = parse_caps(bus_index, device, function);
                        if let Some(caps) = caps {
                            let bar_low = read32(bus_index, device, function, 0x10 + 16);
                            let bar_high = read32(bus_index, device, function, 0x14 + 16);
                            let bar_base = ((bar_low & !0xfu32) as u64) | ((bar_high as u64) << 32);
                            if bar_base != 0 && bar_base < 0x1_0000_0000 {
                                let common = caps.common.unwrap_or((0, 0));
                                let isr = caps.isr.unwrap_or((0, 0));
                                let device_cfg = caps.device.unwrap_or((0, 0));
                                let notify = caps.notify.unwrap_or((0, 0, 0));
                                let end = core::cmp::max(
                                    core::cmp::max(common.0 + common.1, isr.0 + isr.1),
                                    core::cmp::max(
                                        device_cfg.0 + device_cfg.1,
                                        notify.0 + notify.1,
                                    ),
                                );
                                let len = ((end as u64) + 4095) & !4095u64;
                                if len > 0 && len <= 64 * 1024 {
                                    let command = read16(bus_index, device, function, PCI_COMMAND);
                                    write16(
                                        bus_index,
                                        device,
                                        function,
                                        PCI_COMMAND,
                                        command | 0x6,
                                    );
                                    let mut entry = DeviceInfo::new(
                                        DeviceKind::VirtioPci,
                                        bar_base,
                                        len,
                                        read8(bus_index, device, function, PCI_INTERRUPT_LINE)
                                            as u32,
                                    );
                                    entry.device_id = device_id;
                                    entry.pci_bus = bus_index;
                                    entry.pci_device = device;
                                    entry.pci_function = function;
                                    entry.pci_bar = caps.bar;
                                    entry.common_offset = common.0;
                                    entry.isr_offset = isr.0;
                                    entry.device_offset = device_cfg.0;
                                    entry.notify_offset = notify.0;
                                    entry.notify_multiplier = notify.2;
                                    let _ = info.push_device(entry);
                                }
                            }
                        }
                    }
                }
                function += 1;
            }
            device += 1;
        }
        bus += 1;
    }
}
