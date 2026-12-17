//! Per-process capability table model.
//!
//! This is the pure, host-testable lookup structure behind the native handle
//! ABI: slot 0 is reserved as invalid, slot generations prevent ABA reuse after
//! a capability is revoked, and rights/badges live in the entry. The global
//! object table (and its `RefCount` ownership) is the next M3 increment; this
//! model stores an opaque object reference per entry.

use funos_abi::{Badge, Error, Handle, Rights, SysResult};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotState {
    Free,
    Used,
    Retired,
}

#[derive(Clone, Copy, Debug)]
struct CapEntry {
    state: SlotState,
    generation: u16,
    object: usize,
    rights: Rights,
    badge: Badge,
}

impl CapEntry {
    const EMPTY: CapEntry = CapEntry {
        state: SlotState::Free,
        generation: 1,
        object: 0,
        rights: Rights::EMPTY,
        badge: Badge::NONE,
    };
}

/// A snapshot of a live capability. `object` is opaque to this module and is
/// expected to be an object-table reference owned by the caller's object model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capability {
    object: usize,
    rights: Rights,
    badge: Badge,
}

impl Capability {
    pub const fn object(self) -> usize {
        self.object
    }

    pub const fn rights(self) -> Rights {
        self.rights
    }

    pub const fn badge(self) -> Badge {
        self.badge
    }
}

/// Per-process capability table. `N` includes the reserved slot 0.
pub struct CapabilityTable<const N: usize> {
    entries: [CapEntry; N],
}

impl<const N: usize> CapabilityTable<N> {
    pub const fn new() -> CapabilityTable<N> {
        CapabilityTable {
            entries: [CapEntry::EMPTY; N],
        }
    }

    /// Install a capability. Returns the new handle or `NoSlots` when the table
    /// has no reusable slot. A generation wrap retires a slot permanently.
    pub fn allocate(&mut self, object: usize, rights: Rights, badge: Badge) -> SysResult<Handle> {
        let limit = if N > u16::MAX as usize + 1 {
            u16::MAX as usize + 1
        } else {
            N
        };
        for slot in 1..limit {
            if self.entries[slot].state == SlotState::Free {
                let entry = &mut self.entries[slot];
                let handle =
                    Handle::from_parts(slot as u16, entry.generation).ok_or(Error::Internal)?;
                entry.state = SlotState::Used;
                entry.object = object;
                entry.rights = rights;
                entry.badge = badge;
                return Ok(handle);
            }
        }
        Err(Error::NoSlots)
    }

    /// Resolve a handle and check the required rights.
    pub fn lookup(&self, handle: Handle, required: Rights) -> SysResult<Capability> {
        if !handle.is_valid() {
            return Err(Error::InvalidHandle);
        }
        let slot = handle.slot() as usize;
        if slot >= N {
            return Err(Error::InvalidHandle);
        }
        let entry = &self.entries[slot];
        if entry.state != SlotState::Used || entry.generation != handle.generation() {
            return Err(Error::StaleHandle);
        }
        if !entry.rights.contains(required) {
            return Err(Error::AccessDenied);
        }
        Ok(Capability {
            object: entry.object,
            rights: entry.rights,
            badge: entry.badge,
        })
    }

    /// Remove a capability and return the object reference it held. The caller
    /// must release that reference through the object table.
    pub fn revoke(&mut self, handle: Handle) -> SysResult<Capability> {
        if !handle.is_valid() {
            return Err(Error::InvalidHandle);
        }
        let slot = handle.slot() as usize;
        if slot >= N {
            return Err(Error::InvalidHandle);
        }
        let entry = &mut self.entries[slot];
        if entry.state != SlotState::Used || entry.generation != handle.generation() {
            return Err(Error::StaleHandle);
        }
        let removed = Capability {
            object: entry.object,
            rights: entry.rights,
            badge: entry.badge,
        };
        entry.object = 0;
        entry.rights = Rights::EMPTY;
        entry.badge = Badge::NONE;
        match entry.generation.checked_add(1) {
            Some(next) if next != 0 => {
                entry.generation = next;
                entry.state = SlotState::Free;
            }
            _ => {
                entry.generation = 0;
                entry.state = SlotState::Retired;
            }
        }
        Ok(removed)
    }
}

impl<const N: usize> Default for CapabilityTable<N> {
    fn default() -> CapabilityTable<N> {
        CapabilityTable::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{CapabilityTable, SlotState};
    use funos_abi::{Badge, Error, Handle, Rights};

    fn cap<const N: usize>(
        table: &mut CapabilityTable<N>,
        object: usize,
        rights: Rights,
    ) -> Handle {
        table
            .allocate(object, rights, Badge::new(7))
            .expect("capability allocation")
    }

    #[test]
    fn allocate_lookup_and_revoke() {
        let mut table = CapabilityTable::<8>::new();
        let handle = cap(&mut table, 0x1234, Rights::READ.union(Rights::WRITE));
        let found = table.lookup(handle, Rights::READ).unwrap();
        assert_eq!(found.object(), 0x1234);
        assert_eq!(found.rights(), Rights::READ.union(Rights::WRITE));
        assert_eq!(found.badge(), Badge::new(7));
        let removed = table.revoke(handle).unwrap();
        assert_eq!(removed.object(), 0x1234);
        assert_eq!(table.lookup(handle, Rights::EMPTY), Err(Error::StaleHandle));
        assert_eq!(table.revoke(handle), Err(Error::StaleHandle));
    }

    #[test]
    fn rights_are_checked() {
        let mut table = CapabilityTable::<8>::new();
        let handle = cap(&mut table, 7, Rights::READ);
        assert!(table.lookup(handle, Rights::READ).is_ok());
        assert_eq!(
            table.lookup(handle, Rights::READ.union(Rights::WRITE)),
            Err(Error::AccessDenied)
        );
        assert_eq!(
            table.lookup(handle, Rights::EMPTY).map(|c| c.object()),
            Ok(7)
        );
    }

    #[test]
    fn invalid_and_out_of_range_handles_are_rejected() {
        let table = CapabilityTable::<8>::new();
        assert_eq!(
            table.lookup(Handle::INVALID, Rights::EMPTY),
            Err(Error::InvalidHandle)
        );
        let out_of_range = Handle::from_parts(9, 1).unwrap();
        assert_eq!(
            table.lookup(out_of_range, Rights::EMPTY),
            Err(Error::InvalidHandle)
        );
    }

    #[test]
    fn generation_changes_and_old_handle_is_stale() {
        let mut table = CapabilityTable::<8>::new();
        let first = cap(&mut table, 11, Rights::READ);
        table.revoke(first).unwrap();
        let second = table.allocate(12, Rights::READ, Badge::NONE).unwrap();
        assert_eq!(first.slot(), second.slot());
        assert_ne!(first.generation(), second.generation());
        assert_eq!(table.lookup(first, Rights::EMPTY), Err(Error::StaleHandle));
        assert_eq!(table.lookup(second, Rights::EMPTY).unwrap().object(), 12);
    }

    #[test]
    fn table_full_and_no_generation_zero() {
        let mut table = CapabilityTable::<3>::new();
        let a = cap(&mut table, 1, Rights::READ);
        let b = cap(&mut table, 2, Rights::READ);
        assert_ne!(a.slot(), b.slot());
        assert_eq!(
            table.allocate(3, Rights::READ, Badge::NONE),
            Err(Error::NoSlots)
        );
        assert!(b.generation() != 0);
    }

    #[test]
    fn generation_wrap_retires_slot() {
        let mut table = CapabilityTable::<3>::new();
        let first = cap(&mut table, 1, Rights::READ);
        let forced = Handle::from_parts(first.slot(), u16::MAX).unwrap();
        table.entries[1].generation = u16::MAX;
        table.revoke(forced).unwrap();
        assert_eq!(table.entries[1].state, SlotState::Retired);
        let second = table.allocate(2, Rights::READ, Badge::NONE).unwrap();
        assert_eq!(second.slot(), 2);
        assert_eq!(
            table.allocate(3, Rights::READ, Badge::NONE),
            Err(Error::NoSlots)
        );
    }
}
