//! Atomic object lifetime foundation for future capability/object tables.
//!
//! Capability and object representations are fixed by the M3 design (ADR-0013);
//! this module only provides the portable reference-count primitive those
//! representations can use across CPUs.

use core::sync::atomic::{AtomicUsize, Ordering};

use capax_abi::{Error, SysResult};

/// Upper bound chosen so an increment can never wrap `usize`.
const MAX_REFERENCES: usize = usize::MAX / 2;

/// A reference count for a kernel object. `new` starts at one reference.
pub struct RefCount {
    count: AtomicUsize,
}

impl RefCount {
    pub const fn new() -> RefCount {
        RefCount {
            count: AtomicUsize::new(1),
        }
    }

    pub fn get(&self) -> usize {
        self.count.load(Ordering::Acquire)
    }

    /// Add a reference. Returns false if the count is zero (already released) or
    /// at the overflow bound.
    pub fn try_add(&self) -> bool {
        let mut current = self.count.load(Ordering::Relaxed);
        loop {
            if current == 0 || current >= MAX_REFERENCES {
                return false;
            }
            match self.count.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return true,
                Err(actual) => current = actual,
            }
        }
    }

    /// Drop a reference. Returns true only for the release that reaches zero.
    /// Releasing an already-zero count returns false.
    pub fn release(&self) -> bool {
        let mut current = self.count.load(Ordering::Relaxed);
        loop {
            if current == 0 {
                return false;
            }
            let next = current - 1;
            match self.count.compare_exchange_weak(
                current,
                next,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return next == 0,
                Err(actual) => current = actual,
            }
        }
    }

    pub fn is_unique(&self) -> bool {
        self.get() == 1
    }
}

impl Default for RefCount {
    fn default() -> RefCount {
        RefCount::new()
    }
}

/// Internal global object id: 16-bit slot plus 16-bit generation. Object ids
/// are not user handles; a capability table maps user handles to object ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(u32);

impl ObjectId {
    pub const INVALID: ObjectId = ObjectId(0);
    pub const SLOT_MASK: u32 = 0x0000_ffff;
    pub const GENERATION_MASK: u32 = 0xffff_0000;

    pub const fn from_parts(slot: u16, generation: u16) -> Option<ObjectId> {
        if slot == 0 || generation == 0 {
            None
        } else {
            Some(ObjectId(((generation as u32) << 16) | slot as u32))
        }
    }

    pub const fn from_raw(raw: u32) -> ObjectId {
        ObjectId(raw)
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

/// Coarse object class used by the global object table before M3 object
/// control blocks are implemented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectKind {
    Thread,
    AddressSpace,
    Process,
    Endpoint,
    Notification,
    SharedMemory,
    DeviceDirectory,
    Device,
    DmaBuffer,
}

impl ObjectKind {
    /// Only objects whose capabilities may cross an endpoint. Process/Thread/
    /// AddressSpace handles stay with the holder that created or spawned them;
    /// future Device/Surface kinds opt in through this list.
    pub const fn is_transferable(self) -> bool {
        matches!(
            self,
            ObjectKind::Endpoint
                | ObjectKind::Notification
                | ObjectKind::SharedMemory
                | ObjectKind::DeviceDirectory
                | ObjectKind::Device
                | ObjectKind::DmaBuffer
                | ObjectKind::Process
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SlotState {
    Free,
    Used,
    Retired,
}

struct ObjectSlot {
    state: SlotState,
    generation: u16,
    kind: Option<ObjectKind>,
    object: usize,
    refs: RefCount,
}

impl ObjectSlot {
    fn new() -> ObjectSlot {
        ObjectSlot {
            state: SlotState::Free,
            generation: 1,
            kind: None,
            object: 0,
            refs: RefCount::new(),
        }
    }
}

/// Snapshot of a live object-table entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectInfo {
    kind: ObjectKind,
    object: usize,
}

impl ObjectInfo {
    pub const fn kind(self) -> ObjectKind {
        self.kind
    }

    /// Opaque control-block reference owned by the object layer.
    pub const fn object(self) -> usize {
        self.object
    }
}

/// Global object registry with generation-protected ids and reference counts.
///
/// The object table owns the initial reference returned by `create`. A
/// capability or mapping that references the object calls `retain` and later
/// `release`; the slot is freed when the last reference is released.
pub struct ObjectTable<const N: usize> {
    slots: [ObjectSlot; N],
}

impl<const N: usize> ObjectTable<N> {
    pub fn new() -> ObjectTable<N> {
        ObjectTable {
            slots: [(); N].map(|_| ObjectSlot::new()),
        }
    }

    pub fn create(&mut self, kind: ObjectKind, object: usize) -> SysResult<ObjectId> {
        let limit = if N > u16::MAX as usize + 1 {
            u16::MAX as usize + 1
        } else {
            N
        };
        for slot in 1..limit {
            if self.slots[slot].state == SlotState::Free {
                let entry = &mut self.slots[slot];
                let id =
                    ObjectId::from_parts(slot as u16, entry.generation).ok_or(Error::Internal)?;
                entry.state = SlotState::Used;
                entry.kind = Some(kind);
                entry.object = object;
                entry.refs = RefCount::new();
                return Ok(id);
            }
        }
        Err(Error::NoSlots)
    }

    pub fn lookup(&self, id: ObjectId) -> SysResult<ObjectInfo> {
        let entry = self.entry(id)?;
        Ok(ObjectInfo {
            kind: entry.kind.ok_or(Error::Internal)?,
            object: entry.object,
        })
    }

    /// Add a reference for a capability, mapping, or in-flight IPC message.
    pub fn retain(&mut self, id: ObjectId) -> SysResult<()> {
        let entry = self.entry_mut(id)?;
        if entry.refs.try_add() {
            Ok(())
        } else {
            Err(Error::Internal)
        }
    }

    /// Drop a reference. The slot is reclaimed (and its generation advanced)
    /// when the last reference is released.
    pub fn release(&mut self, id: ObjectId) -> SysResult<()> {
        self.release_report(id).map(|_| ())
    }

    /// Drop a reference and report the object payload only for the release that
    /// frees the slot. Callers use the report to tear down endpoint,
    /// notification, shared-memory, or process resources after the object is
    /// no longer reachable.
    pub fn release_report(&mut self, id: ObjectId) -> SysResult<Option<ObjectInfo>> {
        let entry = self.entry_mut(id)?;
        if !entry.refs.release() {
            return Ok(None);
        }
        let info = ObjectInfo {
            kind: entry.kind.ok_or(Error::Internal)?,
            object: entry.object,
        };
        entry.kind = None;
        entry.object = 0;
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
        Ok(Some(info))
    }

    pub fn references(&self, id: ObjectId) -> SysResult<usize> {
        Ok(self.entry(id)?.refs.get())
    }

    fn entry(&self, id: ObjectId) -> SysResult<&ObjectSlot> {
        if !id.is_valid() {
            return Err(Error::InvalidHandle);
        }
        let slot = id.slot() as usize;
        if slot >= N {
            return Err(Error::InvalidHandle);
        }
        let entry = &self.slots[slot];
        if entry.state != SlotState::Used || entry.generation != id.generation() {
            return Err(Error::StaleHandle);
        }
        Ok(entry)
    }

    fn entry_mut(&mut self, id: ObjectId) -> SysResult<&mut ObjectSlot> {
        if !id.is_valid() {
            return Err(Error::InvalidHandle);
        }
        let slot = id.slot() as usize;
        if slot >= N {
            return Err(Error::InvalidHandle);
        }
        let entry = &mut self.slots[slot];
        if entry.state != SlotState::Used || entry.generation != id.generation() {
            return Err(Error::StaleHandle);
        }
        Ok(entry)
    }
}

impl<const N: usize> Default for ObjectTable<N> {
    fn default() -> ObjectTable<N> {
        ObjectTable::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{ObjectId, ObjectKind, ObjectTable, RefCount};
    use capax_abi::Error;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn refcount_roundtrip() {
        let count = RefCount::new();
        assert!(count.is_unique());
        assert!(count.try_add());
        assert_eq!(count.get(), 2);
        assert!(!count.release());
        assert!(count.is_unique());
        assert!(count.release());
        assert_eq!(count.get(), 0);
        assert!(!count.try_add());
        assert!(!count.release());
    }

    #[test]
    fn concurrent_adds_and_releases() {
        let count = Arc::new(RefCount::new());
        let mut threads = Vec::new();
        for _ in 0..4 {
            let count = Arc::clone(&count);
            threads.push(thread::spawn(move || {
                for _ in 0..1000 {
                    assert!(count.try_add());
                }
                for _ in 0..1000 {
                    assert!(!count.release());
                }
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(count.get(), 1);
        assert!(count.is_unique());
    }

    #[test]
    fn concurrent_last_release_has_one_winner() {
        let count = Arc::new(RefCount::new());
        for _ in 0..3 {
            assert!(count.try_add());
        }
        let winners = Arc::new(AtomicUsize::new(0));
        let mut threads = Vec::new();
        for _ in 0..4 {
            let count = Arc::clone(&count);
            let winners = Arc::clone(&winners);
            threads.push(thread::spawn(move || {
                if count.release() {
                    winners.fetch_add(1, Ordering::SeqCst);
                }
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(winners.load(Ordering::SeqCst), 1);
        assert_eq!(count.get(), 0);
        assert!(!count.try_add());
    }

    #[test]
    fn object_table_retains_and_reclaims() {
        let mut table = ObjectTable::<8>::new();
        let id = table.create(ObjectKind::Thread, 0x1000).unwrap();
        assert_eq!(table.references(id), Ok(1));
        let info = table.lookup(id).unwrap();
        assert_eq!(info.kind(), ObjectKind::Thread);
        assert_eq!(info.object(), 0x1000);
        table.retain(id).unwrap();
        assert_eq!(table.references(id), Ok(2));
        table.release(id).unwrap();
        assert_eq!(table.references(id), Ok(1));
        assert_eq!(table.lookup(id).unwrap().object(), 0x1000);
        table.release(id).unwrap();
        assert_eq!(table.lookup(id), Err(Error::StaleHandle));
    }

    #[test]
    fn transfer_whitelist_excludes_process_and_thread_handles() {
        assert!(ObjectKind::Endpoint.is_transferable());
        assert!(ObjectKind::Notification.is_transferable());
        assert!(ObjectKind::SharedMemory.is_transferable());
        assert!(ObjectKind::DeviceDirectory.is_transferable());
        assert!(ObjectKind::Device.is_transferable());
        assert!(ObjectKind::DmaBuffer.is_transferable());
        assert!(ObjectKind::Process.is_transferable());
        assert!(!ObjectKind::Thread.is_transferable());
        assert!(!ObjectKind::AddressSpace.is_transferable());
    }

    #[test]
    fn object_id_generation_changes_on_reuse() {
        let mut table = ObjectTable::<4>::new();
        let first = table.create(ObjectKind::Endpoint, 1).unwrap();
        table.release(first).unwrap();
        let second = table.create(ObjectKind::Endpoint, 2).unwrap();
        assert_eq!(first.slot(), second.slot());
        assert_ne!(first.generation(), second.generation());
        assert_eq!(table.lookup(first), Err(Error::StaleHandle));
        assert_eq!(table.lookup(second).unwrap().object(), 2);
    }

    #[test]
    fn object_table_full_and_invalid_ids() {
        let mut table = ObjectTable::<3>::new();
        let a = table.create(ObjectKind::Notification, 1).unwrap();
        let b = table.create(ObjectKind::SharedMemory, 2).unwrap();
        assert_ne!(a, b);
        assert_eq!(table.create(ObjectKind::Thread, 3), Err(Error::NoSlots));
        assert_eq!(table.lookup(ObjectId::INVALID), Err(Error::InvalidHandle));
        let out_of_range = ObjectId::from_parts(9, 1).unwrap();
        assert_eq!(table.lookup(out_of_range), Err(Error::InvalidHandle));
    }

    #[test]
    fn generation_wrap_retires_object_slot() {
        let mut table = ObjectTable::<3>::new();
        let first = table.create(ObjectKind::Thread, 1).unwrap();
        table.slots[1].generation = u16::MAX;
        let forced = ObjectId::from_parts(first.slot(), u16::MAX).unwrap();
        table.release(forced).unwrap();
        assert_eq!(table.slots[1].state, super::SlotState::Retired);
        let second = table.create(ObjectKind::Thread, 2).unwrap();
        assert_eq!(second.slot(), 2);
        assert_eq!(table.create(ObjectKind::Thread, 3), Err(Error::NoSlots));
    }

    #[test]
    fn release_report_only_reports_last_reference() {
        let mut table = ObjectTable::<4>::new();
        let id = table.create(ObjectKind::Endpoint, 7).unwrap();
        table.retain(id).unwrap();
        assert_eq!(table.release_report(id), Ok(None));
        let info = table.release_report(id).unwrap().unwrap();
        assert_eq!(info.kind(), ObjectKind::Endpoint);
        assert_eq!(info.object(), 7);
        assert_eq!(table.release_report(id), Err(Error::StaleHandle));
    }

    #[test]
    fn capability_style_retain_before_install_and_release_after_revoke() {
        use crate::cap::CapabilityTable;
        use capax_abi::{Badge, Rights};

        let mut objects = ObjectTable::<4>::new();
        let id = objects.create(ObjectKind::Thread, 0x2000).unwrap();
        objects.retain(id).unwrap();
        let mut caps = CapabilityTable::<4>::new();
        let handle = caps
            .allocate(id.raw() as usize, Rights::READ, Badge::NONE)
            .unwrap();
        let removed = caps.revoke(handle).unwrap();
        let from_cap = ObjectId::from_raw(removed.object() as u32);
        assert_eq!(from_cap, id);
        objects.release(from_cap).unwrap();
        assert_eq!(objects.references(id), Ok(1));
        objects.release(id).unwrap();
        assert_eq!(objects.lookup(id), Err(Error::StaleHandle));
    }
}
