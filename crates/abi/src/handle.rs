//! Native capability handles and per-handle metadata types.
//!
//! Handles are 32-bit opaque tokens on every target. Bits 0..14 are a
//! per-process capability-table slot, bits 15..30 are a generation, and bit 31
//! is reserved zero so a handle also fits the non-negative return half of the
//! signed-word syscall ABI on 32-bit targets. The rights and badge live in the
//! table entry, not in the token, so copying or revoking a capability does not
//! require changing the handle format.

/// A 32-bit native handle. Zero (slot 0 or generation 0) is invalid, as is any
/// raw value with bit 31 set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle(u32);

impl Handle {
    pub const INVALID: Handle = Handle(0);
    pub const SLOT_BITS: u32 = 15;
    pub const GENERATION_BITS: u32 = 16;
    pub const SLOT_MASK: u32 = 0x0000_7fff;
    pub const GENERATION_SHIFT: u32 = 15;
    pub const GENERATION_MASK: u32 = 0x7fff_8000;
    pub const RESERVED_MASK: u32 = 0x8000_0000;

    pub const fn from_parts(slot: u16, generation: u16) -> Option<Handle> {
        if slot == 0 || slot as u32 > Self::SLOT_MASK || generation == 0 {
            None
        } else {
            Some(Handle(
                ((generation as u32) << Self::GENERATION_SHIFT) | slot as u32,
            ))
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
        ((self.0 & Self::GENERATION_MASK) >> Self::GENERATION_SHIFT) as u16
    }

    pub const fn is_valid(self) -> bool {
        self.0 & Self::RESERVED_MASK == 0 && self.slot() != 0 && self.generation() != 0
    }
}

impl Default for Handle {
    fn default() -> Handle {
        Handle::INVALID
    }
}

/// Fixed capability slots installed for the first user process. A fresh
/// process has generation 1 in these slots. The M4a init process receives the
/// DeviceDirectory in slot 1.
pub const BOOTSTRAP_CAP0: u32 = 0x8001;
pub const BOOTSTRAP_CAP1: u32 = 0x8002;
pub const BOOTSTRAP_CAP2: u32 = 0x8003;
pub const BOOTSTRAP_CAP3: u32 = 0x8004;
pub const BOOTSTRAP_CAP4: u32 = 0x8005;
pub const BOOTSTRAP_CAP5: u32 = 0x8006;
pub const BOOTSTRAP_CAP6: u32 = 0x8007;
pub const BOOTSTRAP_CAP7: u32 = 0x8008;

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
        assert_eq!(handle.raw(), 0x55e6_9234);
        assert!(handle.is_valid());
        assert_eq!(Handle::from_parts(0, 1), None);
        assert_eq!(Handle::from_parts(0x1234, 0), None);
        assert_eq!(Handle::from_parts(0x8000, 1), None);
        assert!(!Handle::INVALID.is_valid());
        assert_eq!(Handle::default(), Handle::INVALID);
    }

    #[test]
    fn raw_handle_never_has_the_signed_result_bit() {
        let max = Handle::from_parts(0x7fff, 0xffff).unwrap();
        assert_eq!(max.raw(), 0x7fff_ffff);
        assert!(max.is_valid());
        assert!(max.raw() <= isize::MAX as u32);
        assert!(!Handle::from_raw(0x8000_0001).is_valid());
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
