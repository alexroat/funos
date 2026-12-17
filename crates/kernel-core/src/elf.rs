//! Static ELF64 executable parsing for the first M3 init loader.
//!
//! Only the program-header subset needed to load a static M3 executable is
//! accepted: little-endian, 64-bit, executable, page-compatible PT_LOAD
//! segments. The parser is allocation-free so the kernel can run it on the
//! boot module bytes directly.

#![forbid(unsafe_code)]

pub const MAX_LOAD_SEGMENTS: usize = 8;
pub const ELF_MAGIC: [u8; 4] = [0x7f, b'E', b'L', b'F'];
pub const ELFCLASS64: u8 = 2;
pub const ELFDATA2LSB: u8 = 1;
pub const ET_EXEC: u16 = 2;
pub const PT_LOAD: u32 = 1;
pub const PF_X: u32 = 1;
pub const PF_W: u32 = 2;
pub const PF_R: u32 = 4;
const ELF64_HEADER_SIZE: usize = 64;
const ELF64_PHDR_SIZE: usize = 56;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElfError {
    TooSmall,
    BadMagic,
    UnsupportedClass,
    UnsupportedEndian,
    UnsupportedType,
    UnsupportedMachine,
    BadHeader,
    BadProgramHeaders,
    TooManySegments,
    BadSegment,
    BadRange,
    EntryNotExecutable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElfSegment {
    pub vaddr: u64,
    pub offset: u64,
    pub filesz: u64,
    pub memsz: u64,
    pub flags: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElfImage {
    entry: u64,
    segments: [ElfSegment; MAX_LOAD_SEGMENTS],
    segment_count: usize,
}

impl ElfImage {
    pub const fn entry(&self) -> u64 {
        self.entry
    }

    pub fn segments(&self) -> &[ElfSegment] {
        &self.segments[..self.segment_count]
    }
}

fn le16(bytes: &[u8], offset: usize) -> Option<u16> {
    let end = offset.checked_add(2)?;
    let data = bytes.get(offset..end)?;
    Some(u16::from_le_bytes([data[0], data[1]]))
}

fn le32(bytes: &[u8], offset: usize) -> Option<u32> {
    let end = offset.checked_add(4)?;
    let data = bytes.get(offset..end)?;
    Some(u32::from_le_bytes([data[0], data[1], data[2], data[3]]))
}

fn le64(bytes: &[u8], offset: usize) -> Option<u64> {
    let end = offset.checked_add(8)?;
    let data = bytes.get(offset..end)?;
    Some(u64::from_le_bytes([
        data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
    ]))
}

/// Parse a static ELF64 executable.
///
/// `machine` is the expected `e_machine` value (for example 183 for AArch64).
/// Every loadable segment and the entry point must lie inside the supplied
/// user window.
pub fn parse_elf64(
    bytes: &[u8],
    window_base: u64,
    window_end: u64,
    machine: u16,
) -> Result<ElfImage, ElfError> {
    if bytes.len() < ELF64_HEADER_SIZE {
        return Err(ElfError::TooSmall);
    }
    if bytes[0..4] != ELF_MAGIC {
        return Err(ElfError::BadMagic);
    }
    if bytes[4] != ELFCLASS64 {
        return Err(ElfError::UnsupportedClass);
    }
    if bytes[5] != ELFDATA2LSB {
        return Err(ElfError::UnsupportedEndian);
    }
    if bytes[6] != 1 {
        return Err(ElfError::BadHeader);
    }
    if le16(bytes, 16) != Some(ET_EXEC) {
        return Err(ElfError::UnsupportedType);
    }
    if le16(bytes, 18) != Some(machine) {
        return Err(ElfError::UnsupportedMachine);
    }
    if le32(bytes, 20) != Some(1) || le16(bytes, 52) != Some(ELF64_HEADER_SIZE as u16) {
        return Err(ElfError::BadHeader);
    }
    let entry = le64(bytes, 24).ok_or(ElfError::BadHeader)?;
    let phoff = le64(bytes, 32).ok_or(ElfError::BadHeader)?;
    let phentsize = le16(bytes, 54).ok_or(ElfError::BadHeader)? as usize;
    let phnum = le16(bytes, 56).ok_or(ElfError::BadHeader)? as usize;
    if phentsize < ELF64_PHDR_SIZE {
        return Err(ElfError::BadProgramHeaders);
    }
    if phnum == 0 {
        return Err(ElfError::BadProgramHeaders);
    }
    let table_end = phoff
        .checked_add(
            (phentsize as u64)
                .checked_mul(phnum as u64)
                .ok_or(ElfError::BadProgramHeaders)?,
        )
        .ok_or(ElfError::BadProgramHeaders)?;
    if table_end > bytes.len() as u64 {
        return Err(ElfError::BadProgramHeaders);
    }

    let mut image = ElfImage {
        entry,
        segments: [ElfSegment {
            vaddr: 0,
            offset: 0,
            filesz: 0,
            memsz: 0,
            flags: 0,
        }; MAX_LOAD_SEGMENTS],
        segment_count: 0,
    };

    let mut index = 0usize;
    while index < phnum {
        let base = phoff as usize + index * phentsize;
        let p_type = le32(bytes, base).ok_or(ElfError::BadProgramHeaders)?;
        if p_type == PT_LOAD {
            if image.segment_count == MAX_LOAD_SEGMENTS {
                return Err(ElfError::TooManySegments);
            }
            let flags = le32(bytes, base + 4).ok_or(ElfError::BadProgramHeaders)?;
            let offset = le64(bytes, base + 8).ok_or(ElfError::BadProgramHeaders)?;
            let vaddr = le64(bytes, base + 16).ok_or(ElfError::BadProgramHeaders)?;
            let filesz = le64(bytes, base + 32).ok_or(ElfError::BadProgramHeaders)?;
            let memsz = le64(bytes, base + 40).ok_or(ElfError::BadProgramHeaders)?;
            if filesz > memsz {
                return Err(ElfError::BadSegment);
            }
            let file_end = offset.checked_add(filesz).ok_or(ElfError::BadRange)?;
            if file_end > bytes.len() as u64 {
                return Err(ElfError::BadRange);
            }
            let memory_end = vaddr.checked_add(memsz).ok_or(ElfError::BadRange)?;
            if vaddr < window_base || memory_end > window_end {
                return Err(ElfError::BadRange);
            }
            if memsz != 0 {
                image.segments[image.segment_count] = ElfSegment {
                    vaddr,
                    offset,
                    filesz,
                    memsz,
                    flags,
                };
                image.segment_count += 1;
            }
        }
        index += 1;
    }
    if image.segment_count == 0 {
        return Err(ElfError::BadProgramHeaders);
    }

    // Segments must not overlap; the loader maps whole pages.
    let mut i = 0usize;
    while i < image.segment_count {
        let a = image.segments[i];
        let a_end = a.vaddr + a.memsz;
        let mut j = i + 1;
        while j < image.segment_count {
            let b = image.segments[j];
            let b_end = b.vaddr + b.memsz;
            if a.vaddr < b_end && b.vaddr < a_end {
                return Err(ElfError::BadSegment);
            }
            j += 1;
        }
        i += 1;
    }

    if entry < window_base || entry >= window_end {
        return Err(ElfError::EntryNotExecutable);
    }
    let mut executable = false;
    let mut index = 0usize;
    while index < image.segment_count {
        let segment = image.segments[index];
        if segment.flags & PF_X != 0
            && entry >= segment.vaddr
            && entry < segment.vaddr + segment.memsz
        {
            executable = true;
            break;
        }
        index += 1;
    }
    if !executable {
        return Err(ElfError::EntryNotExecutable);
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::{parse_elf64, ElfError, PF_R, PF_W, PF_X};

    const BASE: u64 = 0x0000_0100_0000_0000;
    const END: u64 = BASE + (1 << 30);
    const MACHINE: u16 = 183;

    fn put16(bytes: &mut [u8], offset: usize, value: u16) {
        bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }
    fn put32(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    fn put64(bytes: &mut [u8], offset: usize, value: u64) {
        bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn image() -> Vec<u8> {
        let mut bytes = vec![0u8; 0x400];
        bytes[0..4].copy_from_slice(&super::ELF_MAGIC);
        bytes[4] = 2;
        bytes[5] = 1;
        bytes[6] = 1;
        put16(&mut bytes, 16, 2);
        put16(&mut bytes, 18, MACHINE);
        put32(&mut bytes, 20, 1);
        put64(&mut bytes, 24, BASE + 0x1000);
        put64(&mut bytes, 32, 64);
        put16(&mut bytes, 52, 64);
        put16(&mut bytes, 54, 56);
        put16(&mut bytes, 56, 1);
        put32(&mut bytes, 64, 1);
        put32(&mut bytes, 68, PF_R | PF_X);
        put64(&mut bytes, 72, 0x200);
        put64(&mut bytes, 80, BASE + 0x1000);
        put64(&mut bytes, 96, 4);
        put64(&mut bytes, 104, 8);
        bytes[0x200..0x204].copy_from_slice(&[1, 2, 3, 4]);
        bytes
    }

    #[test]
    fn parses_executable_segment_and_entry() {
        let image = parse_elf64(&image(), BASE, END, MACHINE).unwrap();
        assert_eq!(image.entry(), BASE + 0x1000);
        assert_eq!(image.segments().len(), 1);
        let segment = image.segments()[0];
        assert_eq!(segment.vaddr, BASE + 0x1000);
        assert_eq!(segment.offset, 0x200);
        assert_eq!(segment.filesz, 4);
        assert_eq!(segment.memsz, 8);
        assert_eq!(segment.flags, PF_R | PF_X);
    }

    #[test]
    fn rejects_bad_headers_and_ranges() {
        assert_eq!(
            parse_elf64(&[0; 10], BASE, END, MACHINE),
            Err(ElfError::TooSmall)
        );
        let mut bytes = image();
        bytes[0] = 0;
        assert_eq!(
            parse_elf64(&bytes, BASE, END, MACHINE),
            Err(ElfError::BadMagic)
        );
        let mut bytes = image();
        put64(&mut bytes, 80, BASE - 1);
        assert_eq!(
            parse_elf64(&bytes, BASE, END, MACHINE),
            Err(ElfError::BadRange)
        );
        let mut bytes = image();
        put64(&mut bytes, 96, 9);
        assert_eq!(
            parse_elf64(&bytes, BASE, END, MACHINE),
            Err(ElfError::BadSegment)
        );
        let mut bytes = image();
        put32(&mut bytes, 68, PF_R | PF_W);
        assert_eq!(
            parse_elf64(&bytes, BASE, END, MACHINE),
            Err(ElfError::EntryNotExecutable)
        );
    }
}
