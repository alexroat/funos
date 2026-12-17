//! Native capability handles and per-handle metadata types.
//!
//! Handles are 32-bit opaque tokens on every target. The low 16 bits are a
//! per-process capability-table slot and the high 16 bits are a generation. The
//! rights and badge live in the table entry, not in the token, so copying or
//! revoking a capability does not require changing the handle format.

/// A 32-bit native handle. Zero (slot 0 or generation 0) is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle(u32);

impl Handle {
    pub const INVALID: Handle = Handle(0);
    pub const SLOT_BITS: u32 = 16;
    pub const GENERATION_BITS: u32 = 16;
    pub const SLOT_MASK: u32 = 0x0000_ffff;
    pub const GENERATION_MASK: u32 = 0xffff_0000;

    pub const fn from_parts(slot: u16, generation: u16) -> Option<Handle> {
        if slot == 0 || generation == 0 {
            None
        } else {
            Some(Handle(((generation as u32) << 16) | slot as u32))
        }
    }

    /// Decode an ABI value. The caller must validate it with `is_valid` or by
    /// looking it up in a capability table.
    pub const fn from_raw(raw: u32) -> Handle {
        Handle(raw)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }

    pub const fn slot(self) -> u16 {
        (self.0 & Self::SLOT_MASK) as u16
    }

    pub const fn generation(self) -> u16 {
        ((self.0 & Self::GENERATION_MASK) >> 16) as u16
    }

    pub const fn is_valid(self) -> bool {
        self.slot() != 0 && self.generation() != 0
    }
}

impl Default for Handle {
    fn default() -> Handle {
        Handle::INVALID
    }
}

/// Capability rights. Objects validate which rights are meaningful for their
/// type; the capability table only enforces monotonic derivation (a copy may
/// remove rights, never add them).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rights(u32);

impl Rights {
    pub const EMPTY: Rights = Rights(0);
    pub const READ: Rights = Rights(1 << 0);
    pub const WRITE: Rights = Rights(1 << 1);
    pub const EXEC: Rights = Rights(1 << 2);
    pub const MAP: Rights = Rights(1 << 3);
    pub const SEND: Rights = Rights(1 << 4);
    pub const RECV: Rights = Rights(1 << 5);
    pub const WAIT: Rights = Rights(1 << 6);
    pub const SIGNAL: Rights = Rights(1 << 7);
    pub const DUPLICATE: Rights = Rights(1 << 8);
    pub const TRANSFER: Rights = Rights(1 << 9);
    pub const MANAGE: Rights = Rights(1 << 10);
    pub const ALL: Rights = Rights((1 << 11) - 1);

    pub const fn from_bits(bits: u32) -> Option<Rights> {
        if bits & !Rights::ALL.0 == 0 {
            Some(Rights(bits))
        } else {
            None
        }
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, required: Rights) -> bool {
        self.0 & required.0 == required.0
    }

    pub const fn union(self, other: Rights) -> Rights {
        Rights(self.0 | other.0)
    }

    pub const fn intersect(self, other: Rights) -> Rights {
        Rights(self.0 & other.0)
    }

    pub const fn without(self, removed: Rights) -> Rights {
        Rights(self.0 & !removed.0)
    }
}

/// Opaque per-capability badge, commonly used to identify the sender of a
/// message on an endpoint. Zero means no badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Badge(u32);

impl Badge {
    pub const NONE: Badge = Badge(0);

    pub const fn new(value: u32) -> Badge {
        Badge(value)
    }

    pub const fn value(self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{Badge, Handle, Rights};

    #[test]
    fn handle_parts_roundtrip_and_zero_is_invalid() {
        let handle = Handle::from_parts(0x1234, 0xabcd).unwrap();
        assert_eq!(handle.slot(), 0x1234);
        assert_eq!(handle.generation(), 0xabcd);
        assert_eq!(handle.raw(), 0xabcd_1234);
        assert!(handle.is_valid());
        assert_eq!(Handle::from_parts(0, 1), None);
        assert_eq!(Handle::from_parts(0x1234, 0), None);
        assert!(!Handle::INVALID.is_valid());
        assert_eq!(Handle::default(), Handle::INVALID);
    }

    #[test]
    fn rights_are_monotonic_bitsets() {
        let rw = Rights::READ.union(Rights::WRITE);
        assert!(rw.contains(Rights::READ));
        assert!(rw.contains(Rights::WRITE));
        assert!(!rw.contains(Rights::EXEC));
        assert_eq!(rw.without(Rights::WRITE), Rights::READ);
        assert_eq!(Rights::from_bits(Rights::ALL.bits()), Some(Rights::ALL));
        assert_eq!(Rights::from_bits(Rights::ALL.bits() + 1), None);
    }

    #[test]
    fn badge_is_opaque_metadata() {
        assert_eq!(Badge::NONE.value(), 0);
        assert_eq!(Badge::new(0xdead_beef).value(), 0xdead_beef);
    }
}
