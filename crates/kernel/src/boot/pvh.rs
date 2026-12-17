//! PVH / Xen HVM start-info parsing for QEMU's x86_64 direct-boot path.
//!
//! QEMU starts the 64-bit image through the PVH ELF note. The handoff is a
//! Xen HVM `start_info` structure passed in EBX. M1 consumes only the memory
//! map, command line, and module list.

use funos_abi::{Arch, BootInfo, BootModule, BootProtocol, MemoryKind, MemoryRegion};

pub const MAGIC: u32 = 0x336e_c578;

const MAX_CMDLINE: usize = funos_abi::MAX_CMDLINE;

// x86/HVM start_info offsets.
const START_INFO_VERSION: u64 = 4;
const START_INFO_NR_MODULES: u64 = 12;
const START_INFO_MODLIST: u64 = 16;
const START_INFO_CMDLINE: u64 = 24;
const START_INFO_RSDP: u64 = 32;
const START_INFO_MEMMAP: u64 = 40;
const START_INFO_MEMMAP_ENTRIES: u64 = 48;

const MODULE_ENTRY_SIZE: u64 = 32;
const MEMMAP_ENTRY_SIZE: u64 = 24;
const MEMMAP_VERSION_MIN: u64 = 1;

/// Parse a PVH start-info structure at `start_info`.
///
/// # Safety
///
/// `start_info` must point to a valid Xen HVM start_info structure and all
/// physical pointers it contains must be readable under the current identity
/// mapping. This is guaranteed by the boot contract.
pub unsafe fn parse(start_info: u64) -> BootInfo {
    let mut info = BootInfo::new(Arch::X86_64, BootProtocol::Pvh);
    if start_info == 0 {
        return info;
    }

    // SAFETY: bootloader-contract-supplied start_info is readable.
    let magic = unsafe { read_u32(start_info) };
    if magic != MAGIC {
        return info;
    }
    // SAFETY: version is part of the same structure, read after magic validation.
    let version = unsafe { read_u32(start_info + START_INFO_VERSION) } as u64;

    if version >= MEMMAP_VERSION_MIN {
        // SAFETY: version 1 and later extend the structure with these fields.
        let memmap = unsafe { read_u64(start_info + START_INFO_MEMMAP) };
        // SAFETY: same structure.
        let entries = unsafe { read_u32(start_info + START_INFO_MEMMAP_ENTRIES) } as u64;
        // SAFETY: entry count and base were supplied by the bootloader; the
        // parser bounds the number consumed by BootInfo capacity.
        unsafe { parse_memory_map(memmap, entries, &mut info) };
    }

    // SAFETY: module list metadata is part of start_info.
    let nr_modules = unsafe { read_u32(start_info + START_INFO_NR_MODULES) } as u64;
    // SAFETY: same structure.
    let modlist = unsafe { read_u64(start_info + START_INFO_MODLIST) };
    let mut i = 0u64;
    if nr_modules > funos_abi::MAX_BOOT_MODULES as u64 {
        info.note_module_truncation();
    }
    let limit = if nr_modules > funos_abi::MAX_BOOT_MODULES as u64 {
        funos_abi::MAX_BOOT_MODULES as u64
    } else {
        nr_modules
    };
    while i < limit && modlist != 0 {
        let entry = modlist + i * MODULE_ENTRY_SIZE;
        // SAFETY: bootloader-supplied module list, bounded by module count.
        let start = unsafe { read_u64(entry) };
        // SAFETY: same module entry.
        let size = unsafe { read_u64(entry + 8) };
        if size != 0 {
            info.push_module(BootModule::new(start, size));
        }
        i += 1;
    }

    // SAFETY: RSDP pointer is part of start_info; the ACPI parser validates
    // its signature and checksum and falls back to the low-memory scan.
    let rsdp = unsafe { read_u64(start_info + START_INFO_RSDP) };
    if rsdp != 0 && unsafe { super::acpi::parse_rsdp(rsdp, &mut info) } {
        // CPU topology populated from MADT.
    } else {
        // SAFETY: the legacy RSDP window is identity-mapped at boot.
        let _ = unsafe { super::acpi::scan_low_rsdp(&mut info) };
    }

    // SAFETY: command-line pointer is part of start_info and points to a
    // NUL-terminated string when non-zero.
    let cmdline = unsafe { read_u64(start_info + START_INFO_CMDLINE) };
    if cmdline != 0 {
        let mut buffer = [0u8; MAX_CMDLINE];
        // SAFETY: bootloader-supplied C string, bounded by our buffer.
        let len = unsafe { read_cstr(cmdline, &mut buffer) };
        info.set_command_line(&buffer[..len]);
    }

    info
}

/// # Safety
///
/// `base` must point to `entries` readable memory-map entries of 24 bytes each.
unsafe fn parse_memory_map(base: u64, entries: u64, info: &mut BootInfo) {
    let mut i = 0u64;
    if entries > funos_abi::MAX_MEMORY_REGIONS as u64 {
        info.note_memory_truncation();
    }
    let limit = if entries > funos_abi::MAX_MEMORY_REGIONS as u64 {
        funos_abi::MAX_MEMORY_REGIONS as u64
    } else {
        entries
    };
    while i < limit && base != 0 {
        let entry = base + i * MEMMAP_ENTRY_SIZE;
        // SAFETY: bootloader-supplied memory-map array, within entry count.
        let region_base = unsafe { read_u64(entry) };
        // SAFETY: same memory-map entry.
        let region_len = unsafe { read_u64(entry + 8) };
        // SAFETY: same memory-map entry.
        let region_type = unsafe { read_u32(entry + 16) };
        if region_len != 0 {
            info.push_memory(MemoryRegion::new(
                region_base,
                region_len,
                MemoryKind::from_standard_type(region_type),
            ));
        }
        i += 1;
    }
}

/// # Safety
///
/// `address` must be a readable physical address and `out.len()` must not
/// exceed the readable region at `address`.
unsafe fn read_cstr(address: u64, out: &mut [u8]) -> usize {
    let mut len = 0usize;
    while len < out.len() {
        // SAFETY: caller guarantees the string is readable; we stop at the
        // first NUL or at our buffer limit.
        let byte = unsafe { (address as *const u8).add(len).read() };
        if byte == 0 {
            break;
        }
        out[len] = byte;
        len += 1;
    }
    len
}

/// # Safety
///
/// `address` must be a readable address for a 32-bit little-endian value.
unsafe fn read_u32(address: u64) -> u32 {
    // SAFETY: caller guarantees the load is within bootloader-supplied memory.
    let value = unsafe { (address as *const u32).read_unaligned() };
    u32::from_le(value)
}

/// # Safety
///
/// `address` must be a readable address for a 64-bit little-endian value.
unsafe fn read_u64(address: u64) -> u64 {
    // SAFETY: caller guarantees the load is within bootloader-supplied memory.
    let value = unsafe { (address as *const u64).read_unaligned() };
    u64::from_le(value)
}
