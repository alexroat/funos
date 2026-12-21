//! Thread objects and their metadata.
//!
//! A `ThreadTable` owns thread metadata such as priority, kind, stack pointer,
//! address space, entry point, and saved context. Ready-queue membership and
//! current-thread selection live separately in `runqueue::RunQueue`, so later
//! SMP work can keep global thread objects while each CPU has its own run queue.

#![forbid(unsafe_code)]

/// Default scheduler capacity for host tests and legacy boot-smoke callers.
pub const MAX_THREADS: usize = 16;
/// Largest capacity representable by the current u64 ready bitsets.
pub const MAX_SCHEDULABLE_THREADS: usize = 64;
pub const PRIORITY_LEVELS: usize = 8;
pub const PRIORITY_IDLE: u8 = (PRIORITY_LEVELS - 1) as u8;
/// Thread is a kernel/idle thread not bound to a user process.
pub const NO_PROCESS: usize = usize::MAX;

/// Internal thread id: low 16 bits are the table slot, high 16 bits are the
/// object generation. Generation 0 is invalid; slot 0 is a valid scheduler slot
/// (the handle ABI's slot-0 reservation is separate). Stale ids never resolve
/// to a reclaimed or reused thread.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ThreadId(u32);

impl ThreadId {
    pub const INVALID: ThreadId = ThreadId(0);
    pub const SLOT_MASK: u32 = 0x0000_ffff;
    pub const GENERATION_MASK: u32 = 0xffff_0000;

    pub const fn from_parts(slot: u16, generation: u16) -> Option<ThreadId> {
        if generation == 0 {
            None
        } else {
            Some(ThreadId(((generation as u32) << 16) | slot as u32))
        }
    }

    pub const fn from_raw(raw: u32) -> ThreadId {
        ThreadId(raw)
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

    pub const fn index(self) -> usize {
        self.slot() as usize
    }

    pub const fn is_valid(self) -> bool {
        self.generation() != 0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThreadState {
    Unused,
    Reserved,
    Ready,
    Running,
    Blocked,
    Dead,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThreadKind {
    Idle,
    Kernel,
    User,
}

#[derive(Clone, Copy)]
struct Thread {
    state: ThreadState,
    generation: u16,
    priority: u8,
    kind: ThreadKind,
    /// Architecture-specific saved trap-frame pointer. Opaque to this module.
    context: usize,
    stack_top: u64,
    entry: usize,
    arg: usize,
    address_space: usize,
    process: usize,
    cpu: usize,
    tls: usize,
    owns_address_space: bool,
}

const EMPTY_THREAD: Thread = Thread {
    state: ThreadState::Unused,
    generation: 1,
    priority: PRIORITY_IDLE,
    kind: ThreadKind::Kernel,
    context: 0,
    stack_top: 0,
    entry: 0,
    arg: 0,
    address_space: 0,
    process: NO_PROCESS,
    cpu: 0,
    tls: 0,
    owns_address_space: true,
};

/// Resources returned when a dead thread slot is reclaimed. The caller owns
/// releasing the stack and address space through the kernel object layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadResources {
    stack_top: u64,
    address_space: usize,
    owns_address_space: bool,
}

impl ThreadResources {
    pub const fn stack_top(self) -> u64 {
        self.stack_top
    }

    pub const fn address_space(self) -> usize {
        self.address_space
    }

    pub const fn owns_address_space(self) -> bool {
        self.owns_address_space
    }
}

/// Thread-control-block storage. `N` is the configured capacity; the current
/// run-queue bitsets support at most `MAX_SCHEDULABLE_THREADS`.
pub struct ThreadTable<const N: usize = MAX_THREADS> {
    threads: [Thread; N],
}

impl<const N: usize> ThreadTable<N> {
    pub const fn new() -> ThreadTable<N> {
        ThreadTable {
            threads: [EMPTY_THREAD; N],
        }
    }

    /// Reserve a thread slot. The architecture layer builds the initial trap
    /// frame using the returned id, then calls `publish`.
    pub fn reserve(&mut self, priority: u8, kind: ThreadKind) -> Option<ThreadId> {
        if priority as usize >= PRIORITY_LEVELS {
            return None;
        }
        let limit = core::cmp::min(N, MAX_SCHEDULABLE_THREADS);
        let mut index = 0usize;
        while index < limit {
            if self.threads[index].state == ThreadState::Unused
                && self.threads[index].generation != 0
            {
                let generation = self.threads[index].generation;
                let id = ThreadId::from_parts(index as u16, generation)?;
                let thread = &mut self.threads[index];
                thread.state = ThreadState::Reserved;
                thread.priority = priority;
                thread.kind = kind;
                thread.context = 0;
                thread.stack_top = 0;
                thread.entry = 0;
                thread.arg = 0;
                thread.address_space = 0;
                thread.process = NO_PROCESS;
                thread.cpu = 0;
                thread.tls = 0;
                thread.owns_address_space = true;
                return Some(id);
            }
            index += 1;
        }
        None
    }

    /// Fill in a reserved thread and mark it ready. The run queue enqueues it.
    #[allow(clippy::too_many_arguments)]
    pub fn publish(
        &mut self,
        id: ThreadId,
        context: usize,
        stack_top: u64,
        entry: usize,
        arg: usize,
        address_space: usize,
    ) -> bool {
        let index = id.index();
        if index >= N
            || self.threads[index].state != ThreadState::Reserved
            || self.threads[index].generation != id.generation()
        {
            return false;
        }
        let thread = &mut self.threads[index];
        thread.context = context;
        thread.stack_top = stack_top;
        thread.entry = entry;
        thread.arg = arg;
        thread.address_space = address_space;
        thread.state = ThreadState::Ready;
        true
    }

    pub fn state(&self, id: ThreadId) -> Option<ThreadState> {
        self.get(id).map(|thread| thread.state)
    }

    pub fn priority(&self, id: ThreadId) -> Option<u8> {
        self.get(id).map(|thread| thread.priority)
    }

    pub fn kind(&self, id: ThreadId) -> Option<ThreadKind> {
        self.get(id).map(|thread| thread.kind)
    }

    pub fn context(&self, id: ThreadId) -> Option<usize> {
        self.get(id).map(|thread| thread.context)
    }

    pub fn stack_top(&self, id: ThreadId) -> Option<u64> {
        self.get(id).map(|thread| thread.stack_top)
    }

    pub fn entry(&self, id: ThreadId) -> Option<usize> {
        self.get(id).map(|thread| thread.entry)
    }

    pub fn arg(&self, id: ThreadId) -> Option<usize> {
        self.get(id).map(|thread| thread.arg)
    }

    pub fn address_space(&self, id: ThreadId) -> Option<usize> {
        self.get(id).map(|thread| thread.address_space)
    }

    pub fn process(&self, id: ThreadId) -> Option<usize> {
        self.get(id).map(|thread| thread.process)
    }

    /// Find a live thread bound to a process. The current kernel has one user
    /// thread per process; later multi-threaded processes will need an explicit
    /// thread handle rather than this first-match helper.
    pub fn thread_for_process(&self, process: usize) -> Option<ThreadId> {
        let limit = core::cmp::min(N, MAX_SCHEDULABLE_THREADS);
        let mut index = 0usize;
        while index < limit {
            let thread = &self.threads[index];
            if thread.state != ThreadState::Unused
                && thread.state != ThreadState::Dead
                && thread.process == process
            {
                return ThreadId::from_parts(index as u16, thread.generation);
            }
            index += 1;
        }
        None
    }

    /// CPU that owns this thread's run-queue membership.
    pub fn cpu(&self, id: ThreadId) -> Option<usize> {
        self.get(id).map(|thread| thread.cpu)
    }

    pub fn set_tls(&mut self, id: ThreadId, tls: usize) -> bool {
        match self.get_mut(id) {
            Some(thread) => {
                thread.tls = tls;
                true
            }
            None => false,
        }
    }

    pub fn tls(&self, id: ThreadId) -> Option<usize> {
        self.get(id).map(|thread| thread.tls)
    }

    pub fn set_address_space_owner(&mut self, id: ThreadId, owner: bool) -> bool {
        match self.get_mut(id) {
            Some(thread) => {
                thread.owns_address_space = owner;
                true
            }
            None => false,
        }
    }

    /// Does another live thread belong to the same process?
    pub fn has_other_thread(&self, process: usize, exclude: ThreadId) -> bool {
        let limit = core::cmp::min(N, MAX_SCHEDULABLE_THREADS);
        let mut index = 0usize;
        while index < limit {
            let thread = &self.threads[index];
            if thread.state != ThreadState::Unused
                && thread.state != ThreadState::Dead
                && thread.process == process
                && ThreadId::from_parts(index as u16, thread.generation) != Some(exclude)
            {
                return true;
            }
            index += 1;
        }
        false
    }

    pub fn set_cpu(&mut self, id: ThreadId, cpu: usize) -> bool {
        match self.get_mut(id) {
            Some(thread) => {
                thread.cpu = cpu;
                true
            }
            None => false,
        }
    }

    pub fn set_process(&mut self, id: ThreadId, process: usize) -> bool {
        match self.get_mut(id) {
            Some(thread) => {
                thread.process = process;
                true
            }
            None => false,
        }
    }

    pub fn set_address_space(&mut self, id: ThreadId, address_space: usize) -> bool {
        match self.get_mut(id) {
            Some(thread) => {
                thread.address_space = address_space;
                true
            }
            None => false,
        }
    }

    pub fn set_context(&mut self, id: ThreadId, context: usize) -> bool {
        match self.get_mut(id) {
            Some(thread) => {
                thread.context = context;
                true
            }
            None => false,
        }
    }

    pub(crate) fn set_state(&mut self, id: ThreadId, state: ThreadState) -> bool {
        match self.get_mut(id) {
            Some(thread) => {
                thread.state = state;
                true
            }
            None => false,
        }
    }

    /// Mark the currently running thread blocked. Its saved context remains in
    /// the thread table until the run queue switches away.
    pub fn block(&mut self, id: ThreadId) -> bool {
        match self.get_mut(id) {
            Some(thread) if thread.state == ThreadState::Running => {
                thread.state = ThreadState::Blocked;
                true
            }
            _ => false,
        }
    }

    /// Make a blocked thread ready and return its priority so the run queue can
    /// enqueue it.
    pub fn wake(&mut self, id: ThreadId) -> Option<u8> {
        let thread = self.get_mut(id)?;
        if thread.state != ThreadState::Blocked {
            return None;
        }
        thread.state = ThreadState::Ready;
        Some(thread.priority)
    }

    pub fn mark_dead(&mut self, id: ThreadId) -> bool {
        match self.get_mut(id) {
            Some(thread) => {
                thread.state = ThreadState::Dead;
                true
            }
            None => false,
        }
    }

    /// Reclaim a dead thread slot and return its kernel stack/address-space
    /// ownership. The slot's generation advances so stale ThreadIds are
    /// rejected; a generation wrap retires the slot (generation 0).
    pub fn reclaim(&mut self, id: ThreadId) -> Option<ThreadResources> {
        let index = id.index();
        if index >= N {
            return None;
        }
        let thread = &mut self.threads[index];
        if thread.state != ThreadState::Dead || thread.generation != id.generation() {
            return None;
        }
        let resources = ThreadResources {
            stack_top: thread.stack_top,
            address_space: thread.address_space,
            owns_address_space: thread.owns_address_space,
        };
        thread.state = ThreadState::Unused;
        thread.generation = match thread.generation.checked_add(1) {
            Some(next) if next != 0 => next,
            _ => 0,
        };
        thread.priority = PRIORITY_IDLE;
        thread.kind = ThreadKind::Kernel;
        thread.context = 0;
        thread.stack_top = 0;
        thread.entry = 0;
        thread.arg = 0;
        thread.address_space = 0;
        thread.process = NO_PROCESS;
        thread.cpu = 0;
        Some(resources)
    }

    /// Find the first dead thread other than `excluded` without reclaiming it.
    pub fn first_dead_excluding(&self, excluded: Option<ThreadId>) -> Option<ThreadId> {
        for index in 0..N {
            let thread = &self.threads[index];
            if thread.state == ThreadState::Dead {
                if let Some(id) = ThreadId::from_parts(index as u16, thread.generation) {
                    if Some(id) != excluded {
                        return Some(id);
                    }
                }
            }
        }
        None
    }

    /// Find the first dead thread not present in a set of CPU current/idle
    /// exclusions. Used by the per-CPU reaper to avoid freeing a thread that
    /// another CPU still has selected.
    pub fn first_dead_excluding_any(&self, excluded: &[Option<ThreadId>]) -> Option<ThreadId> {
        for index in 0..N {
            let thread = &self.threads[index];
            if thread.state == ThreadState::Dead {
                if let Some(id) = ThreadId::from_parts(index as u16, thread.generation) {
                    if !excluded.contains(&Some(id)) {
                        return Some(id);
                    }
                }
            }
        }
        None
    }

    /// Return the current generation-bearing id for a table slot, if live.
    pub fn id_at(&self, index: usize) -> Option<ThreadId> {
        if index >= N {
            return None;
        }
        let thread = &self.threads[index];
        if thread.state == ThreadState::Unused {
            return None;
        }
        ThreadId::from_parts(index as u16, thread.generation)
    }

    pub fn used_threads(&self) -> usize {
        self.threads
            .iter()
            .filter(|thread| thread.state != ThreadState::Unused)
            .count()
    }

    fn get(&self, id: ThreadId) -> Option<&Thread> {
        let index = id.index();
        if index >= N
            || self.threads[index].state == ThreadState::Unused
            || self.threads[index].generation != id.generation()
        {
            None
        } else {
            Some(&self.threads[index])
        }
    }

    fn get_mut(&mut self, id: ThreadId) -> Option<&mut Thread> {
        let index = id.index();
        if index >= N
            || self.threads[index].state == ThreadState::Unused
            || self.threads[index].generation != id.generation()
        {
            None
        } else {
            Some(&mut self.threads[index])
        }
    }
}

impl<const N: usize> Default for ThreadTable<N> {
    fn default() -> ThreadTable<N> {
        ThreadTable::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{ThreadId, ThreadKind, ThreadState, ThreadTable, MAX_SCHEDULABLE_THREADS};

    #[test]
    fn reserve_publish_and_fields() {
        let mut table = ThreadTable::<8>::new();
        let id = table.reserve(2, ThreadKind::User).unwrap();
        assert_eq!(table.state(id), Some(ThreadState::Reserved));
        assert!(table.publish(id, 0x1234, 0x8000, 0x4000, 7, 0x9000));
        assert_eq!(table.state(id), Some(ThreadState::Ready));
        assert_eq!(table.priority(id), Some(2));
        assert_eq!(table.kind(id), Some(ThreadKind::User));
        assert_eq!(table.context(id), Some(0x1234));
        assert_eq!(table.stack_top(id), Some(0x8000));
        assert_eq!(table.entry(id), Some(0x4000));
        assert_eq!(table.arg(id), Some(7));
        assert_eq!(table.address_space(id), Some(0x9000));
        assert!(table.set_address_space(id, 0xa000));
        assert_eq!(table.address_space(id), Some(0xa000));
    }

    #[test]
    fn block_wake_and_dead_transitions() {
        let mut table = ThreadTable::<8>::new();
        let id = table.reserve(1, ThreadKind::Kernel).unwrap();
        assert!(table.publish(id, 1, 2, 3, 4, 5));
        assert!(table.set_state(id, ThreadState::Blocked));
        assert_eq!(table.wake(id), Some(1));
        assert_eq!(table.state(id), Some(ThreadState::Ready));
        assert_eq!(table.wake(id), None);
        assert!(table.mark_dead(id));
        assert_eq!(table.state(id), Some(ThreadState::Dead));
    }

    #[test]
    fn only_running_threads_can_block() {
        let mut table = ThreadTable::<4>::new();
        let id = table.reserve(1, ThreadKind::Kernel).unwrap();
        assert!(table.publish(id, 1, 2, 3, 4, 5));
        assert!(!table.block(id));
        assert!(table.set_state(id, ThreadState::Running));
        assert!(table.block(id));
        assert_eq!(table.state(id), Some(ThreadState::Blocked));
        assert!(!table.block(id));
    }

    #[test]
    fn capacity_is_bounded_and_configurable() {
        let mut table = ThreadTable::<64>::new();
        for index in 0..MAX_SCHEDULABLE_THREADS {
            let id = table.reserve(1, ThreadKind::Kernel).unwrap();
            assert_eq!(id.index(), index);
        }
        assert!(table.reserve(1, ThreadKind::Kernel).is_none());
        let mut table = ThreadTable::<4>::new();
        for _ in 0..4 {
            assert!(table.reserve(1, ThreadKind::Kernel).is_some());
        }
        assert!(table.reserve(1, ThreadKind::Kernel).is_none());
    }

    #[test]
    fn invalid_ids_are_rejected() {
        let mut table = ThreadTable::<4>::new();
        assert_eq!(table.context(ThreadId::INVALID), None);
        let out_of_range = ThreadId::from_parts(9, 1).unwrap();
        assert_eq!(table.context(out_of_range), None);
        assert!(!table.set_context(out_of_range, 1));
        assert!(!table.mark_dead(out_of_range));
        assert_eq!(table.wake(out_of_range), None);
    }

    #[test]
    fn reclaim_reuses_slot_with_new_generation() {
        let mut table = ThreadTable::<4>::new();
        let first = table.reserve(1, ThreadKind::User).unwrap();
        assert!(table.publish(first, 0x10, 0x9000, 0, 0, 0x4000));
        assert!(table.mark_dead(first));
        let resources = table.reclaim(first).unwrap();
        assert_eq!(resources.stack_top(), 0x9000);
        assert_eq!(resources.address_space(), 0x4000);
        assert_eq!(table.state(first), None);
        let second = table.reserve(1, ThreadKind::Kernel).unwrap();
        assert_eq!(second.index(), first.index());
        assert_ne!(second.generation(), first.generation());
        assert_eq!(table.context(first), None);
        assert!(!table.mark_dead(first));
    }

    #[test]
    fn generation_wrap_retires_slot() {
        let mut table = ThreadTable::<2>::new();
        let first = table.reserve(1, ThreadKind::Kernel).unwrap();
        let second = table.reserve(1, ThreadKind::Kernel).unwrap();
        assert!(table.mark_dead(first));
        assert!(table.mark_dead(second));
        table.threads[0].generation = u16::MAX;
        let forced = ThreadId::from_parts(0, u16::MAX).unwrap();
        assert!(table.reclaim(forced).is_some());
        assert_eq!(table.context(forced), None);
        assert!(table.reclaim(second).is_some());
        let reused = table.reserve(1, ThreadKind::Kernel).unwrap();
        assert_eq!(reused.index(), 1);
        assert!(table.reserve(1, ThreadKind::Kernel).is_none());
    }

    #[test]
    fn thread_carries_its_process_binding() {
        let mut table = ThreadTable::<4>::new();
        let id = table.reserve(1, ThreadKind::User).unwrap();
        assert_eq!(table.process(id), Some(super::NO_PROCESS));
        assert!(table.set_process(id, 3));
        assert_eq!(table.process(id), Some(3));
        assert!(!table.set_process(ThreadId::INVALID, 4));
    }
}
