//! Minimal ACPI RSDP/MADT parsing for x86 CPU topology.
//!
//! Only the CPU list and start method are needed for the SMP gate. The parser
//! validates RSDP signatures/checksums and bounds all XSDT/RSDT/MADT reads.
//! QEMU 128M guests place these tables in low identity-mapped memory.

use capax_abi::{BootInfo, CpuStartMethod};

const RSDP_SIGNATURE: &[u8; 8] = b"RSD PTR ";
const MADT_SIGNATURE: &[u8; 4] = b"APIC";
const RSDP_V1_LEN: usize = 20;
const RSDP_V2_LEN: usize = 36;
const MAX_RSDP_LEN: usize = 4096;
const SDT_HEADER_LEN: usize = 36;
const MADT_HEADER_LEN: usize = 44;
const MAX_TABLE_LEN: usize = 1 << 20;

#[inline]
unsafe fn read_u8(address: u64) -> u8 {
    // SAFETY: caller-provided boot/firmware memory is readable at this address.
    unsafe { (address as *const u8).read_volatile() }
}

#[inline]
unsafe fn read_u32(address: u64) -> u32 {
    // SAFETY: caller-provided boot/firmware memory is readable and may be
    // unaligned; ACPI table pointers are trusted only after header checks.
    unsafe { (address as *const u32).read_unaligned() }
}

#[inline]
unsafe fn read_u64(address: u64) -> u64 {
    // SAFETY: same as read_u32.
    unsafe { (address as *const u64).read_unaligned() }
}

unsafe fn bytes_equal(address: u64, expected: &[u8]) -> bool {
    let mut index = 0usize;
    while index < expected.len() {
        // SAFETY: the caller only points at readable firmware tables.
        if unsafe { read_u8(address + index as u64) } != expected[index] {
            return false;
        }
        index += 1;
    }
    true
}

unsafe fn checksum(address: u64, length: usize) -> bool {
    let mut total: u8 = 0;
    let mut index = 0usize;
    while index < length {
        // SAFETY: caller bounded the table length against readable memory.
        total = total.wrapping_add(unsafe { read_u8(address + index as u64) });
        index += 1;
    }
    total == 0
}

/// Parse an RSDP at `rsdp` and populate the CPU topology from its MADT.
///
/// Returns true when an enabled CPU list was found. All reads are bounded by
/// table lengths validated against firmware-provided headers.
pub unsafe fn parse_rsdp(rsdp: u64, info: &mut BootInfo) -> bool {
    if rsdp == 0 {
        return false;
    }
    // SAFETY: firmware-provided RSDP pointer; signature probe is the first read.
    if !unsafe { bytes_equal(rsdp, RSDP_SIGNATURE) } {
        return false;
    }
    // SAFETY: RSDP fields are part of the same readable structure.
    let revision = unsafe { read_u8(rsdp + 15) };
    let base_len = if revision >= 2 {
        RSDP_V2_LEN
    } else {
        RSDP_V1_LEN
    };
    // SAFETY: the base RSDP is at least 20/36 bytes by ACPI version.
    if !unsafe { checksum(rsdp, base_len) } {
        return false;
    }

    if revision >= 2 {
        // SAFETY: revision 2 extends the RSDP with length and XSDT pointer.
        let length = unsafe { read_u32(rsdp + 20) } as usize;
        if length >= RSDP_V2_LEN && length <= MAX_RSDP_LEN {
            // SAFETY: the extended length is bounded and firmware-readable.
            if !unsafe { checksum(rsdp, length) } {
                return false;
            }
        }
        // SAFETY: v2 RSDP XSDT pointer field.
        let xsdt = unsafe { read_u64(rsdp + 24) };
        if unsafe { find_madt(xsdt, true, info) } {
            return true;
        }
    }
    // SAFETY: v1 RSDP RSDT pointer field.
    let rsdt = unsafe { read_u32(rsdp + 16) } as u64;
    // SAFETY: bounded table walk.
    unsafe { find_madt(rsdt, false, info) }
}

/// Scan the legacy BIOS RSDP window for a valid RSDP.
pub unsafe fn scan_low_rsdp(info: &mut BootInfo) -> bool {
    let mut address = 0xE_0000u64;
    while address < 0x10_0000 {
        // SAFETY: the legacy RSDP search window is identity-mapped at boot.
        if unsafe { bytes_equal(address, RSDP_SIGNATURE) } && unsafe { parse_rsdp(address, info) } {
            return true;
        }
        address += 16;
    }
    false
}

unsafe fn find_madt(table: u64, entries_are_64: bool, info: &mut BootInfo) -> bool {
    if table == 0 {
        return false;
    }
    // SAFETY: firmware table header is readable; signature is checked below.
    let signature_ok = if entries_are_64 {
        unsafe { bytes_equal(table, b"XSDT") }
    } else {
        unsafe { bytes_equal(table, b"RSDT") }
    };
    if !signature_ok {
        return false;
    }
    // SAFETY: SDT length field is part of the validated header.
    let length = unsafe { read_u32(table + 4) } as usize;
    if length < SDT_HEADER_LEN || length > MAX_TABLE_LEN {
        return false;
    }
    let entry_size = if entries_are_64 { 8usize } else { 4usize };
    let entry_count = (length - SDT_HEADER_LEN) / entry_size;
    let mut index = 0usize;
    while index < entry_count {
        let entry = table + (SDT_HEADER_LEN + index * entry_size) as u64;
        // SAFETY: entry is inside the bounded table length.
        let madt = if entries_are_64 {
            unsafe { read_u64(entry) }
        } else {
            unsafe { read_u32(entry) as u64 }
        };
        if madt != 0 && unsafe { bytes_equal(madt, MADT_SIGNATURE) } {
            // SAFETY: signature identified a MADT; parser validates its bounds.
            if unsafe { parse_madt(madt, info) } {
                return true;
            }
        }
        index += 1;
    }
    false
}

unsafe fn parse_madt(madt: u64, info: &mut BootInfo) -> bool {
    // SAFETY: caller validated the MADT signature and boot memory readability.
    let length = unsafe { read_u32(madt + 4) } as usize;
    if length < MADT_HEADER_LEN || length > MAX_TABLE_LEN {
        return false;
    }
    let mut offset = MADT_HEADER_LEN;
    let mut found = false;
    while offset + 2 <= length {
        // SAFETY: entries are within the bounded MADT length.
        let entry_type = unsafe { read_u8(madt + offset as u64) };
        // SAFETY: same bounded entry.
        let entry_len = unsafe { read_u8(madt + offset as u64 + 1) } as usize;
        if entry_len < 2 || offset + entry_len > length {
            break;
        }
        let entry = madt + offset as u64;
        match entry_type {
            0 if entry_len >= 8 => {
                // Local APIC: UID at 2, APIC id at 3, flags at 4.
                // SAFETY: length >= 8 was checked.
                let apic_id = unsafe { read_u8(entry + 3) } as u64;
                // SAFETY: flags field is within the entry.
                let flags = unsafe { read_u32(entry + 4) };
                if flags & 1 != 0 {
                    info.push_cpu(apic_id);
                    found = true;
                }
            }
            9 if entry_len >= 16 => {
                // Local x2APIC: id at 4, flags at 8.
                // SAFETY: length >= 16 was checked.
                let x2apic_id = unsafe { read_u32(entry + 4) } as u64;
                // SAFETY: flags are within the entry.
                let flags = unsafe { read_u32(entry + 8) };
                if flags & 1 != 0 {
                    info.push_cpu(x2apic_id);
                    found = true;
                }
            }
            _ => {}
        }
        offset += entry_len;
    }
    if found {
        info.set_cpu_start(CpuStartMethod::Apic);
    }
    found
}
