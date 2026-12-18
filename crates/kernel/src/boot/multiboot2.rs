//! Multiboot2 information parsing into the normalized `BootInfo`.
//!
//! The Multiboot2 ABI is the primary x86 boot contract. The parser is written
//! against the public specification and is deliberately total over attacker-
//! shaped input: every offset, length, and tag boundary is checked.

use capax_abi::{
    Arch, BootInfo, BootModule, BootProtocol, FramebufferInfo, FramebufferKind, MemoryKind,
    MemoryRegion,
};

pub const MAGIC: u32 = 0x36d7_6289;

const MAX_INFO_SIZE: usize = 16 * 1024 * 1024;

const TAG_END: u32 = 0;
const TAG_COMMAND_LINE: u32 = 1;
const TAG_MODULE: u32 = 3;
const TAG_BASIC_MEMORY: u32 = 4;
const TAG_MEMORY_MAP: u32 = 6;
const TAG_FRAMEBUFFER: u32 = 8;

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let bytes = data.get(offset..end)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn u64_at(data: &[u8], offset: usize) -> Option<u64> {
    let end = offset.checked_add(8)?;
    let bytes = data.get(offset..end)?;
    Some(u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]))
}

fn align_up(value: usize, align: usize) -> Option<usize> {
    value
        .checked_add(align.checked_sub(1)?)
        .map(|v| v & !(align - 1))
}

/// Parse the bootloader-supplied Multiboot2 information at `info_addr`.
///
/// # Safety
///
/// `info_addr` must point to a valid Multiboot2 information structure whose
/// first four bytes are the total size and which remains readable for that
/// many bytes. This is guaranteed by the boot contract before Rust runs.
pub unsafe fn parse(info_addr: u64, arch: Arch) -> BootInfo {
    let mut info = BootInfo::new(arch, BootProtocol::Multiboot2);
    if info_addr == 0 {
        return info;
    }

    let pointer = info_addr as *const u8;
    // SAFETY: the bootloader contract guarantees the first four bytes of the
    // Multiboot2 information structure are readable and contain total_size.
    let total_size = unsafe { (pointer as *const u32).read_unaligned() };
    let total_size = u32::from_le(total_size) as usize;
    if total_size < 8 || total_size > MAX_INFO_SIZE {
        return info;
    }

    // SAFETY: the same boot contract guarantees `total_size` readable bytes
    // starting at the information pointer. The slice is read-only and its
    // lifetime is bounded to this function.
    let bytes = unsafe { core::slice::from_raw_parts(pointer, total_size) };
    info = parse_bytes(bytes, arch);
    info
}

/// Parse a complete Multiboot2 information block.
pub fn parse_bytes(data: &[u8], arch: Arch) -> BootInfo {
    let mut info = BootInfo::new(arch, BootProtocol::Multiboot2);
    let total_size = match u32_at(data, 0) {
        Some(value) => value as usize,
        None => return info,
    };
    if total_size < 8 || total_size > data.len() || total_size > MAX_INFO_SIZE {
        return info;
    }
    let data = &data[..total_size];

    let mut basic_memory: Option<(u32, u32)> = None;
    let mut offset = 8usize;

    while let Some(tag_size) = u32_at(data, offset.checked_add(4).unwrap_or(usize::MAX)) {
        let tag_size = tag_size as usize;
        if tag_size < 8 {
            break;
        }
        let tag_end = match offset.checked_add(tag_size) {
            Some(end) if end <= data.len() => end,
            _ => break,
        };
        let tag_type = match u32_at(data, offset) {
            Some(value) => value,
            None => break,
        };
        let payload = &data[offset + 8..tag_end];

        match tag_type {
            TAG_END => break,
            TAG_COMMAND_LINE => {
                info.set_command_line(payload);
            }
            TAG_BASIC_MEMORY => {
                if let (Some(lower), Some(upper)) = (u32_at(payload, 0), u32_at(payload, 4)) {
                    basic_memory = Some((lower, upper));
                }
            }
            TAG_MEMORY_MAP => {
                parse_memory_map(payload, &mut info);
            }
            TAG_MODULE => {
                if payload.len() >= 8 {
                    if let (Some(start), Some(end)) = (u32_at(payload, 0), u32_at(payload, 4)) {
                        if end > start {
                            info.push_module(BootModule::new(start as u64, (end - start) as u64));
                        }
                    }
                }
            }
            TAG_FRAMEBUFFER => {
                parse_framebuffer(payload, &mut info);
            }
            _ => {}
        }

        offset = match align_up(tag_end, 8) {
            Some(next) if next > offset => next,
            _ => break,
        };
    }

    // A bootloader may supply only the legacy basic-memory tag. Use it as a
    // fallback when no full memory map was present.
    if info.memory_map_len == 0 {
        if let Some((lower_kib, upper_kib)) = basic_memory {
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
    }

    info
}

fn parse_memory_map(payload: &[u8], info: &mut BootInfo) {
    let entry_size = match u32_at(payload, 0) {
        Some(value) => value as usize,
        None => return,
    };
    // A Multiboot2 memory-map entry is 24 bytes: base, length, type, reserved.
    if entry_size < 24 || u32_at(payload, 4).is_none() {
        return;
    }
    let mut offset = 8usize;
    while let Some(end) = offset.checked_add(entry_size) {
        if end > payload.len() {
            break;
        }
        let entry = &payload[offset..end];
        if let Some(base) = u64_at(entry, 0) {
            if let Some(len) = u64_at(entry, 8) {
                if let Some(kind) = u32_at(entry, 16) {
                    if len != 0 {
                        info.push_memory(MemoryRegion::new(
                            base,
                            len,
                            MemoryKind::from_standard_type(kind),
                        ));
                    }
                }
            }
        }
        offset = match offset.checked_add(entry_size) {
            Some(next) if next > offset => next,
            _ => break,
        };
    }
}

fn parse_framebuffer(payload: &[u8], info: &mut BootInfo) {
    if payload.len() < 24 {
        return;
    }
    let address = match u64_at(payload, 0) {
        Some(value) => value,
        None => return,
    };
    let pitch = match u32_at(payload, 8) {
        Some(value) => value,
        None => return,
    };
    let width = match u32_at(payload, 12) {
        Some(value) => value,
        None => return,
    };
    let height = match u32_at(payload, 16) {
        Some(value) => value,
        None => return,
    };
    let bpp = payload[20];
    let kind = match payload[21] {
        1 => FramebufferKind::Rgb,
        2 => FramebufferKind::Text,
        _ => FramebufferKind::Unknown,
    };
    info.framebuffer = Some(FramebufferInfo::new(
        address, width, height, pitch, bpp, kind,
    ));
}
