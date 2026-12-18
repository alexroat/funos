//! Per-process capability table model.
//!
//! This is the pure, host-testable lookup structure behind the native handle
//! ABI: slot 0 is reserved as invalid, slot generations prevent ABA reuse after
//! a capability is revoked, and rights/badges live in the entry. A
//! `CapabilitySpace` pairs the table with the global object table so installing
//! or revoking a capability retains or releases the object reference.

use capax_abi::{Badge, Error, Handle, Rights, SysResult};

use crate::object::{ObjectId, ObjectInfo, ObjectKind, ObjectTable};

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
        // Handle slots are 15 bits; slot 0 is reserved.
        let limit = if N > 0x8000 { 0x8000 } else { N };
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

    /// Clear the slots reserved for fixed bootstrap handles on a fresh
    /// process. Process-slot reuse normally advances generations; the
    /// bootstrap contract requires slots 1..8 generation 1 for a newly created
    /// process. Other slots retain their generations.
    pub fn reset_bootstrap_slots(&mut self) {
        let mut slot = 1usize;
        while slot <= 8 && slot < N {
            self.entries[slot] = CapEntry::EMPTY;
            slot += 1;
        }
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

/// A resolved capability: object identity plus its granted rights and badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CapRef {
    object: ObjectId,
    rights: Rights,
    badge: Badge,
}

impl CapRef {
    pub const fn object(self) -> ObjectId {
        self.object
    }

    pub const fn rights(self) -> Rights {
        self.rights
    }

    pub const fn badge(self) -> Badge {
        self.badge
    }
}

/// One process's capability table paired with the global object table.
///
/// `create` consumes the initial object reference into the new capability;
/// `install` retains an existing object reference; `revoke` releases it.
/// Duplication requires `DUPLICATE` and may only remove rights. Badges are
/// preserved across duplication.
pub struct CapabilitySpace<const N: usize> {
    table: CapabilityTable<N>,
}

impl<const N: usize> CapabilitySpace<N> {
    pub const fn new() -> CapabilitySpace<N> {
        CapabilitySpace {
            table: CapabilityTable::new(),
        }
    }

    /// Create an object and install the initial reference as a capability.
    pub fn create<const O: usize>(
        &mut self,
        objects: &mut ObjectTable<O>,
        kind: ObjectKind,
        payload: usize,
        rights: Rights,
        badge: Badge,
    ) -> SysResult<Handle> {
        let id = objects.create(kind, payload)?;
        match self.table.allocate(id.raw() as usize, rights, badge) {
            Ok(handle) => Ok(handle),
            Err(error) => {
                let _ = objects.release(id);
                Err(error)
            }
        }
    }

    /// Retain an existing object and install it as a capability.
    pub fn install<const O: usize>(
        &mut self,
        objects: &mut ObjectTable<O>,
        id: ObjectId,
        rights: Rights,
        badge: Badge,
    ) -> SysResult<Handle> {
        objects.retain(id)?;
        match self.table.allocate(id.raw() as usize, rights, badge) {
            Ok(handle) => Ok(handle),
            Err(error) => {
                let _ = objects.release(id);
                Err(error)
            }
        }
    }

    pub fn reset_bootstrap_slots(&mut self) {
        self.table.reset_bootstrap_slots();
    }
    /// Clone every live capability into a new space, preserving slot/generation/
    /// rights/badges and retaining each referenced object. Used by fork.
    pub fn clone_for_fork<const O: usize>(
        &self,
        objects: &mut ObjectTable<O>,
    ) -> SysResult<CapabilitySpace<N>> {
        let mut retained = [false; N];
        let mut slot = 1usize;
        while slot < N {
            let entry = &self.table.entries[slot];
            if entry.state == SlotState::Used {
                let id = ObjectId::from_raw(entry.object as u32);
                if let Err(error) = objects.retain(id) {
                    let mut release = 1usize;
                    while release < slot {
                        if retained[release] {
                            let prior = &self.table.entries[release];
                            let _ = objects.release(ObjectId::from_raw(prior.object as u32));
                        }
                        release += 1;
                    }
                    return Err(error);
                }
                retained[slot] = true;
            }
            slot += 1;
        }
        let mut clone = CapabilitySpace::new();
        clone.table.entries = self.table.entries;
        Ok(clone)
    }

    /// Replace this table with a fork clone, releasing any capabilities that
    /// were already present on the target.
    pub fn replace_with_clone<const O: usize>(
        &mut self,
        replacement: CapabilitySpace<N>,
        objects: &mut ObjectTable<O>,
    ) {
        let mut slot = 1usize;
        while slot < N {
            let entry = &self.table.entries[slot];
            if entry.state == SlotState::Used {
                let _ = objects.release_report(ObjectId::from_raw(entry.object as u32));
            }
            slot += 1;
        }
        self.table.entries = replacement.table.entries;
    }

    pub fn is_empty(&self) -> bool {
        self.table
            .entries
            .iter()
            .all(|entry| entry.state != SlotState::Used)
    }

    /// Release every capability and its object reference. Used for process
    /// teardown; slot generations still advance, so old handles cannot resolve.
    pub fn release_all<const O: usize>(&mut self, objects: &mut ObjectTable<O>) {
        let limit = if N > 0x8000 { 0x8000 } else { N };
        let mut slot = 1usize;
        while slot < limit {
            let generation = match self.table.entries[slot].state {
                SlotState::Used => self.table.entries[slot].generation,
                _ => {
                    slot += 1;
                    continue;
                }
            };
            if let Some(handle) = Handle::from_parts(slot as u16, generation) {
                if let Ok(removed) = self.table.revoke(handle) {
                    let id = ObjectId::from_raw(removed.object() as u32);
                    let _ = objects.release(id);
                }
            }
            slot += 1;
        }
    }

    pub fn lookup(&self, handle: Handle, required: Rights) -> SysResult<CapRef> {
        let capability = self.table.lookup(handle, required)?;
        Ok(CapRef {
            object: ObjectId::from_raw(capability.object() as u32),
            rights: capability.rights(),
            badge: capability.badge(),
        })
    }

    /// Remove a capability without releasing its object reference. Used by
    /// capability transfer: the caller moves the reference into an endpoint
    /// queue and releases it later if the queue is destroyed.
    pub fn take(&mut self, handle: Handle, required: Rights) -> SysResult<CapRef> {
        let capability = self.table.lookup(handle, required)?;
        let removed = self.table.revoke(handle)?;
        Ok(CapRef {
            object: ObjectId::from_raw(removed.object() as u32),
            rights: capability.rights(),
            badge: capability.badge(),
        })
    }

    /// Derive a capability with equal or reduced rights. The source must carry
    /// `DUPLICATE`; the badge is preserved so a client cannot spoof identity.
    pub fn duplicate<const O: usize>(
        &mut self,
        objects: &mut ObjectTable<O>,
        handle: Handle,
        new_rights: Rights,
    ) -> SysResult<Handle> {
        let source = self.table.lookup(handle, Rights::DUPLICATE)?;
        if !source.rights().contains(new_rights) {
            return Err(Error::AccessDenied);
        }
        let id = ObjectId::from_raw(source.object() as u32);
        objects.retain(id)?;
        match self
            .table
            .allocate(source.object(), new_rights, source.badge())
        {
            Ok(handle) => Ok(handle),
            Err(error) => {
                let _ = objects.release(id);
                Err(error)
            }
        }
    }

    /// Remove this capability and release the object reference it held.
    pub fn revoke<const O: usize>(
        &mut self,
        objects: &mut ObjectTable<O>,
        handle: Handle,
    ) -> SysResult<()> {
        self.revoke_report(objects, handle).map(|_| ())
    }

    /// Remove this capability and report the freed object payload if this
    /// revocation released the final reference.
    pub fn revoke_report<const O: usize>(
        &mut self,
        objects: &mut ObjectTable<O>,
        handle: Handle,
    ) -> SysResult<Option<ObjectInfo>> {
        let removed = self.table.revoke(handle)?;
        let id = ObjectId::from_raw(removed.object() as u32);
        objects.release_report(id)
    }

    /// Release every capability for process teardown and report every object
    /// that reached its final reference. `out` should have at least `N` entries
    /// to capture every freed object.
    pub fn release_all_report<const O: usize>(
        &mut self,
        objects: &mut ObjectTable<O>,
        out: &mut [Option<ObjectInfo>],
    ) -> usize {
        let limit = if N > 0x8000 { 0x8000 } else { N };
        let mut slot = 1usize;
        let mut reported = 0usize;
        while slot < limit {
            let generation = match self.table.entries[slot].state {
                SlotState::Used => self.table.entries[slot].generation,
                _ => {
                    slot += 1;
                    continue;
                }
            };
            if let Some(handle) = Handle::from_parts(slot as u16, generation) {
                if let Ok(removed) = self.table.revoke(handle) {
                    let id = ObjectId::from_raw(removed.object() as u32);
                    if let Ok(Some(info)) = objects.release_report(id) {
                        if reported < out.len() {
                            out[reported] = Some(info);
                            reported += 1;
                        }
                    }
                }
            }
            slot += 1;
        }
        reported
    }
}

impl<const N: usize> Default for CapabilitySpace<N> {
    fn default() -> CapabilitySpace<N> {
        CapabilitySpace::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{CapabilitySpace, CapabilityTable, SlotState};
    use crate::object::{ObjectId, ObjectKind, ObjectTable};
    use capax_abi::{Badge, Error, Handle, Rights};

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
    fn revocation_reports_only_the_last_reference() {
        let mut objects = ObjectTable::<4>::new();
        let id = objects.create(ObjectKind::Endpoint, 3).unwrap();
        let mut space = CapabilitySpace::<4>::new();
        // First capability consumes the object's initial reference.
        let first = space
            .table
            .allocate(id.raw() as usize, Rights::READ, Badge::NONE)
            .unwrap();
        objects.retain(id).unwrap();
        let second = space
            .table
            .allocate(id.raw() as usize, Rights::READ, Badge::NONE)
            .unwrap();
        assert_eq!(space.revoke_report(&mut objects, first), Ok(None));
        let info = space.revoke_report(&mut objects, second).unwrap().unwrap();
        assert_eq!(info.kind(), ObjectKind::Endpoint);
        assert_eq!(info.object(), 3);
    }

    #[test]
    fn release_all_report_collects_objects_reaching_zero() {
        let mut objects = ObjectTable::<8>::new();
        let mut space = CapabilitySpace::<8>::new();
        let endpoint = space
            .create(
                &mut objects,
                ObjectKind::Endpoint,
                1,
                Rights::READ,
                Badge::NONE,
            )
            .unwrap();
        let _notification = space
            .create(
                &mut objects,
                ObjectKind::Notification,
                2,
                Rights::READ,
                Badge::NONE,
            )
            .unwrap();
        let id = ObjectId::from_raw(
            space
                .lookup(endpoint, Rights::EMPTY)
                .unwrap()
                .object()
                .raw(),
        );
        space
            .install(&mut objects, id, Rights::READ, Badge::NONE)
            .unwrap();
        let mut reports = [None; 8];
        let count = space.release_all_report(&mut objects, &mut reports);
        assert_eq!(count, 2);
        let mut saw_endpoint = false;
        let mut saw_notification = false;
        for report in reports.iter().flatten() {
            saw_endpoint |= report.kind() == ObjectKind::Endpoint && report.object() == 1;
            saw_notification |= report.kind() == ObjectKind::Notification && report.object() == 2;
        }
        assert!(saw_endpoint && saw_notification);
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

    #[test]
    fn capability_space_retains_and_releases_objects() {
        let mut objects = ObjectTable::<8>::new();
        let mut caps = CapabilitySpace::<8>::new();
        let badge = Badge::new(0x55);
        let rights = Rights::READ.union(Rights::WRITE).union(Rights::DUPLICATE);
        let handle = caps
            .create(&mut objects, ObjectKind::Endpoint, 0x100, rights, badge)
            .unwrap();
        let found = caps.lookup(handle, Rights::READ).unwrap();
        assert_eq!(found.badge(), badge);
        assert_eq!(objects.references(found.object()), Ok(1));
        let duplicate = caps.duplicate(&mut objects, handle, Rights::READ).unwrap();
        assert_eq!(objects.references(found.object()), Ok(2));
        assert_eq!(
            caps.lookup(duplicate, Rights::READ).unwrap().rights(),
            Rights::READ
        );
        assert_eq!(caps.lookup(duplicate, Rights::READ).unwrap().badge(), badge);
        caps.revoke(&mut objects, duplicate).unwrap();
        assert_eq!(objects.references(found.object()), Ok(1));
        caps.revoke(&mut objects, handle).unwrap();
        assert_eq!(objects.lookup(found.object()), Err(Error::StaleHandle));
    }

    #[test]
    fn bootstrap_slots_reset_to_generation_one() {
        let mut objects = ObjectTable::<8>::new();
        let mut caps = CapabilitySpace::<8>::new();
        let first = caps
            .create(
                &mut objects,
                ObjectKind::Endpoint,
                1,
                Rights::SEND,
                Badge::NONE,
            )
            .unwrap();
        assert_eq!(first.raw(), 0x8001);
        caps.revoke(&mut objects, first).unwrap();
        let second = caps
            .create(
                &mut objects,
                ObjectKind::Endpoint,
                2,
                Rights::SEND,
                Badge::NONE,
            )
            .unwrap();
        assert_eq!(second.raw(), 0x1_0001);
        caps.revoke(&mut objects, second).unwrap();
        caps.reset_bootstrap_slots();
        let third = caps
            .create(
                &mut objects,
                ObjectKind::Endpoint,
                3,
                Rights::SEND,
                Badge::NONE,
            )
            .unwrap();
        assert_eq!(third.raw(), 0x8001);
    }

    #[test]
    fn take_moves_the_object_reference_out_of_the_table() {
        let mut objects = ObjectTable::<8>::new();
        let mut caps = CapabilitySpace::<8>::new();
        let handle = caps
            .create(
                &mut objects,
                ObjectKind::Endpoint,
                1,
                Rights::SEND.union(Rights::TRANSFER),
                Badge::new(9),
            )
            .unwrap();
        let taken = caps.take(handle, Rights::TRANSFER).unwrap();
        assert_eq!(
            objects.lookup(taken.object()).unwrap().kind(),
            ObjectKind::Endpoint
        );
        assert_eq!(taken.badge(), Badge::new(9));
        assert!(taken.rights().contains(Rights::SEND));
        assert_eq!(caps.lookup(handle, Rights::EMPTY), Err(Error::StaleHandle));
        assert!(objects.lookup(taken.object()).is_ok());
        objects.release(taken.object()).unwrap();
        assert!(objects.lookup(taken.object()).is_err());
    }

    #[test]
    fn duplicate_cannot_add_rights_or_skip_duplicate_right() {
        let mut objects = ObjectTable::<8>::new();
        let mut caps = CapabilitySpace::<8>::new();
        let handle = caps
            .create(
                &mut objects,
                ObjectKind::Notification,
                1,
                Rights::READ.union(Rights::DUPLICATE),
                Badge::NONE,
            )
            .unwrap();
        assert_eq!(
            caps.duplicate(&mut objects, handle, Rights::READ.union(Rights::WRITE)),
            Err(Error::AccessDenied)
        );
        let object = objects.create(ObjectKind::Notification, 2).unwrap();
        let no_duplicate = caps
            .install(&mut objects, object, Rights::READ, Badge::NONE)
            .unwrap();
        objects.release(object).unwrap();
        assert_eq!(
            caps.duplicate(&mut objects, no_duplicate, Rights::READ),
            Err(Error::AccessDenied)
        );
        caps.revoke(&mut objects, handle).unwrap();
        caps.revoke(&mut objects, no_duplicate).unwrap();
        assert_eq!(objects.lookup(object), Err(Error::StaleHandle));
    }

    #[test]
    fn full_capability_table_rolls_back_object_reference() {
        let mut objects = ObjectTable::<8>::new();
        let mut caps = CapabilitySpace::<2>::new();
        caps.create(
            &mut objects,
            ObjectKind::Endpoint,
            1,
            Rights::READ,
            Badge::NONE,
        )
        .unwrap();
        let extra = objects.create(ObjectKind::Endpoint, 2).unwrap();
        assert_eq!(
            caps.install(&mut objects, extra, Rights::READ, Badge::NONE),
            Err(Error::NoSlots)
        );
        assert_eq!(objects.references(extra), Ok(1));
        objects.release(extra).unwrap();
        assert_eq!(objects.lookup(extra), Err(Error::StaleHandle));
    }

    #[test]
    fn release_all_releases_every_object_reference() {
        let mut objects = ObjectTable::<8>::new();
        let mut caps = CapabilitySpace::<8>::new();
        let first = caps
            .create(
                &mut objects,
                ObjectKind::Endpoint,
                1,
                Rights::READ.union(Rights::DUPLICATE),
                Badge::NONE,
            )
            .unwrap();
        let second = caps
            .create(
                &mut objects,
                ObjectKind::Notification,
                2,
                Rights::READ.union(Rights::DUPLICATE),
                Badge::NONE,
            )
            .unwrap();
        assert!(!caps.is_empty());
        caps.release_all(&mut objects);
        assert!(caps.is_empty());
        assert_eq!(caps.lookup(first, Rights::EMPTY), Err(Error::StaleHandle));
        assert_eq!(caps.lookup(second, Rights::EMPTY), Err(Error::StaleHandle));
    }
}
