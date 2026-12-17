//! Small, fixed-format read-only initrd archive.
//!
//! The M3 initrd is a boot-module archive of static ELF images. The format is
//! intentionally allocation-free and bounded so the kernel can validate it at
//! boot and later load named children without a filesystem.
//!
//! Layout (little-endian):
//! - 8 bytes magic `FUNOIRD1`
//! - u32 version (1)
//! - u32 entry count
//! - `count` entries of 24 bytes: name[16], u32 offset, u32 size
//! - file bytes, addressed by absolute archive offsets

#![forbid(unsafe_code)]

pub const MAGIC: &[u8; 8] = b"FUNOIRD1";
pub const VERSION: u32 = 1;
pub const NAME_BYTES: usize = 16;
pub const HEADER_BYTES: usize = 16;
pub const ENTRY_BYTES: usize = NAME_BYTES + 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitrdError {
    Truncated,
    BadMagic,
    UnsupportedVersion,
    BadEntryCount,
    BadEntryRange,
    EmptyName,
}

/// A validated view over an initrd boot module.
#[derive(Clone, Copy, Debug)]
pub struct Initrd<'a> {
    bytes: &'a [u8],
    count: usize,
}

impl<'a> Initrd<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Initrd<'a>, InitrdError> {
        if bytes.len() < HEADER_BYTES {
            return Err(InitrdError::Truncated);
        }
        if &bytes[..8] != MAGIC {
            return Err(InitrdError::BadMagic);
        }
        let version = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        if version != VERSION {
            return Err(InitrdError::UnsupportedVersion);
        }
        let count = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
        let table_end = count
            .checked_mul(ENTRY_BYTES)
            .and_then(|size| HEADER_BYTES.checked_add(size))
            .ok_or(InitrdError::BadEntryCount)?;
        if table_end > bytes.len() {
            return Err(InitrdError::BadEntryCount);
        }
        let initrd = Initrd { bytes, count };
        let mut index = 0usize;
        while index < count {
            let name = initrd.name(index).ok_or(InitrdError::BadEntryRange)?;
            if name.is_empty() {
                return Err(InitrdError::EmptyName);
            }
            let range = initrd.range(index).ok_or(InitrdError::BadEntryRange)?;
            if range.0 < table_end || range.1 > bytes.len() {
                return Err(InitrdError::BadEntryRange);
            }
            index += 1;
        }
        Ok(initrd)
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn entry(&self, index: usize) -> Option<&'a [u8]> {
        if index >= self.count {
            return None;
        }
        let start = HEADER_BYTES + index * ENTRY_BYTES;
        Some(&self.bytes[start..start + ENTRY_BYTES])
    }

    fn name(&self, index: usize) -> Option<&'a [u8]> {
        let entry = self.entry(index)?;
        let raw = &entry[..NAME_BYTES];
        let length = raw.iter().position(|byte| *byte == 0).unwrap_or(NAME_BYTES);
        Some(&raw[..length])
    }

    fn range(&self, index: usize) -> Option<(usize, usize)> {
        let entry = self.entry(index)?;
        let offset = u32::from_le_bytes([entry[16], entry[17], entry[18], entry[19]]) as usize;
        let size = u32::from_le_bytes([entry[20], entry[21], entry[22], entry[23]]) as usize;
        let end = offset.checked_add(size)?;
        Some((offset, end))
    }

    /// Find an exact NUL-padded name and return its file bytes.
    pub fn find(&self, name: &[u8]) -> Option<&'a [u8]> {
        if name.is_empty() || name.len() > NAME_BYTES || name.contains(&0) {
            return None;
        }
        let mut index = 0usize;
        while index < self.count {
            if self.name(index) == Some(name) {
                let (start, end) = self.range(index)?;
                return Some(&self.bytes[start..end]);
            }
            index += 1;
        }
        None
    }
}

pub fn find<'a>(bytes: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    Initrd::parse(bytes).ok()?.find(name)
}

#[cfg(test)]
mod tests {
    use super::{find, Initrd, InitrdError, ENTRY_BYTES, HEADER_BYTES, MAGIC};

    fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let table_end = HEADER_BYTES + entries.len() * ENTRY_BYTES;
        let mut bytes = vec![0u8; table_end];
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&(entries.len() as u32).to_le_bytes());
        for (index, (name, data)) in entries.iter().enumerate() {
            let entry = HEADER_BYTES + index * ENTRY_BYTES;
            let name_bytes = name.as_bytes();
            assert!(name_bytes.len() <= 16);
            bytes[entry..entry + name_bytes.len()].copy_from_slice(name_bytes);
            let offset = bytes.len();
            bytes[entry + 16..entry + 20].copy_from_slice(&(offset as u32).to_le_bytes());
            bytes[entry + 20..entry + 24].copy_from_slice(&(data.len() as u32).to_le_bytes());
            bytes.extend_from_slice(data);
        }
        bytes
    }

    #[test]
    fn parses_and_finds_named_images() {
        let bytes = archive(&[("init", b"init-elf"), ("child", b"child-elf")]);
        let initrd = Initrd::parse(&bytes).unwrap();
        assert_eq!(initrd.len(), 2);
        assert_eq!(initrd.find(b"init"), Some(&b"init-elf"[..]));
        assert_eq!(initrd.find(b"child"), Some(&b"child-elf"[..]));
        assert_eq!(initrd.find(b"missing"), None);
        assert_eq!(find(&bytes, b"child"), Some(&b"child-elf"[..]));
    }

    #[test]
    fn rejects_bad_headers_and_ranges() {
        assert_eq!(
            Initrd::parse(&[0u8; 4]).unwrap_err(),
            InitrdError::Truncated
        );
        let mut bytes = archive(&[("init", b"data")]);
        bytes[0] = 0;
        assert_eq!(Initrd::parse(&bytes).unwrap_err(), InitrdError::BadMagic);
        let mut bytes = archive(&[("init", b"data")]);
        bytes[8..12].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(
            Initrd::parse(&bytes).unwrap_err(),
            InitrdError::UnsupportedVersion
        );
        let mut bytes = archive(&[("init", b"data")]);
        bytes[12..16].copy_from_slice(&100u32.to_le_bytes());
        assert_eq!(
            Initrd::parse(&bytes).unwrap_err(),
            InitrdError::BadEntryCount
        );
        let mut bytes = archive(&[("init", b"data")]);
        bytes[HEADER_BYTES + 16..HEADER_BYTES + 20].copy_from_slice(&1000u32.to_le_bytes());
        assert_eq!(
            Initrd::parse(&bytes).unwrap_err(),
            InitrdError::BadEntryRange
        );
    }

    #[test]
    fn rejects_empty_names_and_long_queries() {
        let mut bytes = archive(&[("init", b"data")]);
        bytes[HEADER_BYTES] = 0;
        assert_eq!(Initrd::parse(&bytes).unwrap_err(), InitrdError::EmptyName);
        let bytes = archive(&[("init", b"data")]);
        assert_eq!(find(&bytes, b""), None);
        assert_eq!(find(&bytes, b"0123456789abcdefg"), None);
    }
}
