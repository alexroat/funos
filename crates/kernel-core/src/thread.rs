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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ThreadId(pub u16);

impl ThreadId {
    pub const fn index(self) -> usize {
        self.0 as usize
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
    priority: u8,
    kind: ThreadKind,
    /// Architecture-specific saved trap-frame pointer. Opaque to this module.
    context: usize,
    stack_top: u64,
    entry: usize,
    arg: usize,
    address_space: usize,
}

const EMPTY_THREAD: Thread = Thread {
    state: ThreadState::Unused,
    priority: PRIORITY_IDLE,
    kind: ThreadKind::Kernel,
    context: 0,
    stack_top: 0,
    entry: 0,
    arg: 0,
    address_space: 0,
};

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
            if self.threads[index].state == ThreadState::Unused {
                let thread = &mut self.threads[index];
                thread.state = ThreadState::Reserved;
                thread.priority = priority;
                thread.kind = kind;
                thread.context = 0;
                thread.stack_top = 0;
                thread.entry = 0;
                thread.arg = 0;
                thread.address_space = 0;
                return Some(ThreadId(index as u16));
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
        if index >= N || self.threads[index].state != ThreadState::Reserved {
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

    pub fn used_threads(&self) -> usize {
        self.threads
            .iter()
            .filter(|thread| thread.state != ThreadState::Unused)
            .count()
    }

    fn get(&self, id: ThreadId) -> Option<&Thread> {
        let index = id.index();
        if index >= N || self.threads[index].state == ThreadState::Unused {
            None
        } else {
            Some(&self.threads[index])
        }
    }

    fn get_mut(&mut self, id: ThreadId) -> Option<&mut Thread> {
        let index = id.index();
        if index >= N || self.threads[index].state == ThreadState::Unused {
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
        assert_eq!(table.context(ThreadId(9)), None);
        assert!(!table.set_context(ThreadId(9), 1));
        assert!(!table.mark_dead(ThreadId(9)));
        assert_eq!(table.wake(ThreadId(9)), None);
    }
}
