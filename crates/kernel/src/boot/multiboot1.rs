//! Multiboot1 information parsing for QEMU's direct x86_32 boot path.
//!
//! Multiboot2 is the primary x86 boot contract. QEMU 9.x direct-boot only
//! understands Multiboot1 for ELF32 images, so the x86_32 kernel carries a
//! companion Multiboot1 header and parses its information structure into the
//! same normalized `BootInfo`.

use funos_abi::{Arch, BootInfo, BootModule, BootProtocol, MemoryKind, MemoryRegion};

pub const MAGIC: u32 = 0x2bad_b002;

const MAX_CMDLINE: usize = funos_abi::MAX_CMDLINE;

// Multiboot1 information-structure offsets.
const INFO_FLAGS: u64 = 0;
const INFO_MEM_LOWER: u64 = 4;
const INFO_MEM_UPPER: u64 = 8;
const INFO_CMDLINE: u64 = 16;
const INFO_MODS_COUNT: u64 = 20;
const INFO_MODS_ADDR: u64 = 24;
const INFO_MMAP_LENGTH: u64 = 44;
const INFO_MMAP_ADDR: u64 = 48;

// Information-structure flag bits.
const INFO_FLAG_MEMORY: u32 = 1 << 0;
const INFO_FLAG_CMDLINE: u32 = 1 << 2;
const INFO_FLAG_MODULES: u32 = 1 << 3;
const INFO_FLAG_MMAP: u32 = 1 << 6;

const MODULE_ENTRY_SIZE: u64 = 16;
const MMAP_MIN_SIZE: u32 = 20;

/// Parse Multiboot1 information at `info_addr`.
///
/// # Safety
///
/// `info_addr` must point to a valid Multiboot1 information structure and all
/// guest-physical pointers inside it must be readable under the kernel's
/// current identity mapping. This is guaranteed by the boot contract.
pub unsafe fn parse(info_addr: u64, arch: Arch) -> BootInfo {
    let mut info = BootInfo::new(arch, BootProtocol::Multiboot1);
    if info_addr == 0 {
        return info;
    }

    // SAFETY: the bootloader contract guarantees a readable Multiboot1
    // information structure at `info_addr`.
    let flags = unsafe { read_u32(info_addr + INFO_FLAGS) };

    if flags & INFO_FLAG_CMDLINE != 0 {
        // SAFETY: `INFO_FLAG_CMDLINE` states that the cmdline pointer is a
        // valid physical pointer to a NUL-terminated string.
        let address = unsafe { read_u32(info_addr + INFO_CMDLINE) } as u64;
        if address != 0 {
            let mut buffer = [0u8; MAX_CMDLINE];
            // SAFETY: bootloader-provided string pointer, bounded by our buffer.
            let len = unsafe { read_cstr(address, &mut buffer) };
            info.set_command_line(&buffer[..len]);
        }
    }

    if flags & INFO_FLAG_MODULES != 0 {
        // SAFETY: bootloader-provided module count/table.
        let count = unsafe { read_u32(info_addr + INFO_MODS_COUNT) };
        // SAFETY: bootloader-provided module count/table.
        let table = unsafe { read_u32(info_addr + INFO_MODS_ADDR) } as u64;
        if count > funos_abi::MAX_BOOT_MODULES as u32 {
            info.note_module_truncation();
        }
        let count = if count > funos_abi::MAX_BOOT_MODULES as u32 {
            funos_abi::MAX_BOOT_MODULES as u32
        } else {
            count
        };
        let mut i = 0u32;
        while i < count {
            let entry = table + (i as u64) * MODULE_ENTRY_SIZE;
            // SAFETY: bounds were checked against the bootloader's module count;
            // each module entry is 16 bytes.
            let start = unsafe { read_u32(entry) } as u64;
            // SAFETY: same module entry as above.
            let end = unsafe { read_u32(entry + 4) } as u64;
            if end > start {
                info.push_module(BootModule::new(start, end - start));
            }
            i += 1;
        }
    }

    let mut have_memory_map = false;
    if flags & INFO_FLAG_MMAP != 0 {
        // SAFETY: bootloader-provided memory-map byte length and base address.
        let length = unsafe { read_u32(info_addr + INFO_MMAP_LENGTH) } as u64;
        // SAFETY: bootloader-provided memory-map byte length and base address.
        let base = unsafe { read_u32(info_addr + INFO_MMAP_ADDR) } as u64;
        if base != 0 && length != 0 {
            have_memory_map = true;
            // SAFETY: bootloader-provided memory-map region; each entry has a
            // self-describing size and the loop stays within `length`.
            unsafe { parse_memory_map(base, length, &mut info) };
        }
    }

    if !have_memory_map && flags & INFO_FLAG_MEMORY != 0 {
        // SAFETY: bootloader-provided basic memory fields.
        let lower_kib = unsafe { read_u32(info_addr + INFO_MEM_LOWER) };
        // SAFETY: bootloader-provided basic memory fields.
        let upper_kib = unsafe { read_u32(info_addr + INFO_MEM_UPPER) };
        if lower_kib != 0 {
            info.push_memory(MemoryRegion::new(
                0,
                (lower_kib as u64) * 1024,
                MemoryKind::Usable,
            ));
        }
        if upper_kib != 0 {
            info.push_memory(MemoryRegion::new(
                1 << 20,
                (upper_kib as u64) * 1024,
                MemoryKind::Usable,
            ));
        }
    }

    // SAFETY: the legacy RSDP window is identity-mapped at boot; this covers
    // Multiboot1 handoffs that do not carry an explicit RSDP pointer.
    let _ = unsafe { super::acpi::scan_low_rsdp(&mut info) };

    info
}

/// # Safety
///
/// `base` must point to the bootloader's memory-map array and `length` must be
/// the readable byte length of that array.
unsafe fn parse_memory_map(base: u64, length: u64, info: &mut BootInfo) {
    let mut consumed = 0u64;
    while consumed + 4 <= length {
        // SAFETY: `consumed + 4 <= length` and the bootloader supplied the map.
        let entry_size = unsafe { read_u32(base + consumed) };
        if entry_size < MMAP_MIN_SIZE {
            break;
        }
        if consumed + 4 + (entry_size as u64) > length {
            break;
        }
        // SAFETY: the entry's declared size was checked against the map length;
        // base/len/type follow the size field.
        let entry = base + consumed + 4;
        // SAFETY: entry is within the checked memory-map region.
        let region_base = unsafe { read_u64(entry) };
        // SAFETY: entry is within the checked memory-map region.
        let region_len = unsafe { read_u64(entry + 8) };
        // SAFETY: entry is within the checked memory-map region.
        let region_type = unsafe { read_u32(entry + 16) };
        if region_len != 0 {
            info.push_memory(MemoryRegion::new(
                region_base,
                region_len,
                MemoryKind::from_standard_type(region_type),
            ));
        }
        consumed = match consumed.checked_add(4 + entry_size as u64) {
            Some(next) if next > consumed => next,
            _ => break,
        };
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
        // first NUL or at the caller-provided buffer limit.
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
/// `address` must be a valid, aligned-or-unaligned readable address for a
/// 32-bit little-endian value.
unsafe fn read_u32(address: u64) -> u32 {
    // SAFETY: caller guarantees the load is within bootloader-supplied memory;
    // read_unaligned permits the unaligned guest-physical layouts used here.
    let value = unsafe { (address as *const u32).read_unaligned() };
    u32::from_le(value)
}

/// # Safety
///
/// `address` must be a valid readable address for a 64-bit little-endian value.
unsafe fn read_u64(address: u64) -> u64 {
    // SAFETY: caller guarantees the load is within bootloader-supplied memory.
    let value = unsafe { (address as *const u64).read_unaligned() };
    u64::from_le(value)
}
