//! Portable thread scheduler logic.
//!
//! The scheduler is a fixed-capacity, priority + round-robin policy object.
//! Architecture code owns stacks, trap frames, and address spaces; this module
//! stores the per-thread metadata and opaque context handles so the policy can
//! be host-tested without privileged instructions or hardware.
//!
//! The structure is deliberately per-CPU-shaped: an instance represents one
//! CPU's ready queues and current thread. Active SMP will instantiate one per
//! CPU and add cross-CPU balancing/wakeup paths.

#![forbid(unsafe_code)]

pub const MAX_THREADS: usize = 16;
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

/// One CPU's scheduler state.
pub struct Scheduler {
    threads: [Thread; MAX_THREADS],
    ready: [u64; PRIORITY_LEVELS],
    rr_cursor: [u8; PRIORITY_LEVELS],
    current: Option<ThreadId>,
    idle: Option<ThreadId>,
    ticks: u64,
    need_resched: bool,
}

impl Scheduler {
    pub const fn new() -> Scheduler {
        Scheduler {
            threads: [EMPTY_THREAD; MAX_THREADS],
            ready: [0; PRIORITY_LEVELS],
            rr_cursor: [0; PRIORITY_LEVELS],
            current: None,
            idle: None,
            ticks: 0,
            need_resched: false,
        }
    }

    /// Reserve a thread slot. The architecture layer builds the initial trap
    /// frame using the returned id, then calls `publish` to make it runnable.
    pub fn reserve(&mut self, priority: u8, kind: ThreadKind) -> Option<ThreadId> {
        if priority as usize >= PRIORITY_LEVELS {
            return None;
        }
        let mut index = 0usize;
        while index < MAX_THREADS {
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

    /// Fill in a reserved thread and enqueue it as ready.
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
        if index >= MAX_THREADS || self.threads[index].state != ThreadState::Reserved {
            return false;
        }
        let thread = &mut self.threads[index];
        thread.context = context;
        thread.stack_top = stack_top;
        thread.entry = entry;
        thread.arg = arg;
        thread.address_space = address_space;
        thread.state = ThreadState::Ready;
        let priority = thread.priority as usize;
        self.ready[priority] |= 1u64 << index;
        true
    }

    pub fn set_idle(&mut self, id: ThreadId) -> bool {
        let index = id.index();
        if index >= MAX_THREADS || self.threads[index].state == ThreadState::Unused {
            return false;
        }
        if self.threads[index].kind != ThreadKind::Idle {
            return false;
        }
        self.idle = Some(id);
        true
    }

    /// Select the first runnable thread and make it current.
    pub fn start(&mut self) -> Option<ThreadId> {
        let next = self.pick_next_ready()?;
        self.threads[next.index()].state = ThreadState::Running;
        self.current = Some(next);
        Some(next)
    }

    /// Advance the timer tick state. The architecture tick handler calls this
    /// before asking the scheduler to preempt the current thread.
    pub fn tick(&mut self) -> u64 {
        self.ticks = self.ticks.wrapping_add(1);
        self.need_resched = true;
        self.ticks
    }

    /// Save the current trap frame and choose the next runnable thread.
    ///
    /// A running thread is placed back in its priority queue before selection.
    /// Dead and blocked threads are not requeued, which is how thread exit and
    /// blocking remove a thread from the CPU.
    pub fn preempt(&mut self, context: usize) -> Option<ThreadId> {
        let current = self.current?;
        self.threads[current.index()].context = context;
        if self.threads[current.index()].state == ThreadState::Running {
            self.threads[current.index()].state = ThreadState::Ready;
            let priority = self.threads[current.index()].priority as usize;
            self.ready[priority] |= 1u64 << current.index();
        }
        self.need_resched = false;
        let next = self.pick_next_ready()?;
        self.threads[next.index()].state = ThreadState::Running;
        self.current = Some(next);
        Some(next)
    }

    pub fn current(&self) -> Option<ThreadId> {
        self.current
    }

    pub fn current_context(&self) -> Option<usize> {
        self.current.map(|id| self.threads[id.index()].context)
    }

    pub fn idle(&self) -> Option<ThreadId> {
        self.idle
    }

    pub fn ticks(&self) -> u64 {
        self.ticks
    }

    pub fn need_resched(&self) -> bool {
        self.need_resched
    }

    pub fn context(&self, id: ThreadId) -> Option<usize> {
        self.get(id).map(|thread| thread.context)
    }

    pub fn kind(&self, id: ThreadId) -> Option<ThreadKind> {
        self.get(id).map(|thread| thread.kind)
    }

    pub fn state(&self, id: ThreadId) -> Option<ThreadState> {
        self.get(id).map(|thread| thread.state)
    }

    pub fn priority(&self, id: ThreadId) -> Option<u8> {
        self.get(id).map(|thread| thread.priority)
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
            Some(thread) if thread.state != ThreadState::Unused => {
                thread.context = context;
                true
            }
            _ => false,
        }
    }

    /// Mark a thread dead and remove it from the ready set if present.
    pub fn mark_dead(&mut self, id: ThreadId) -> bool {
        let index = id.index();
        if index >= MAX_THREADS || self.threads[index].state == ThreadState::Unused {
            return false;
        }
        let priority = self.threads[index].priority as usize;
        self.ready[priority] &= !(1u64 << index);
        self.threads[index].state = ThreadState::Dead;
        true
    }

    /// Mark the current thread dead. It will be switched out by the next trap
    /// or tick; no other thread can be resumed from this call path.
    pub fn exit_current(&mut self) -> bool {
        match self.current {
            Some(id) => self.mark_dead(id),
            None => false,
        }
    }

    /// Block the current thread until `wake` is called.
    pub fn block_current(&mut self) -> bool {
        match self.current {
            Some(id) => {
                self.threads[id.index()].state = ThreadState::Blocked;
                true
            }
            None => false,
        }
    }

    /// Block the current thread, save its context, and select the next
    /// runnable thread immediately. This is the explicit reschedule operation
    /// used by blocking syscalls and IPC waits; it must not rely on the next
    /// timer tick.
    pub fn block_current_and_switch(&mut self, context: usize) -> Option<ThreadId> {
        if !self.block_current() {
            return None;
        }
        self.preempt(context)
    }

    /// Make a blocked thread runnable again.
    pub fn wake(&mut self, id: ThreadId) -> bool {
        let index = id.index();
        if index >= MAX_THREADS || self.threads[index].state != ThreadState::Blocked {
            return false;
        }
        self.threads[index].state = ThreadState::Ready;
        let priority = self.threads[index].priority as usize;
        self.ready[priority] |= 1u64 << index;
        true
    }

    pub fn used_threads(&self) -> usize {
        self.threads
            .iter()
            .filter(|thread| thread.state != ThreadState::Unused)
            .count()
    }

    fn get(&self, id: ThreadId) -> Option<&Thread> {
        let index = id.index();
        if index >= MAX_THREADS || self.threads[index].state == ThreadState::Unused {
            None
        } else {
            Some(&self.threads[index])
        }
    }

    fn get_mut(&mut self, id: ThreadId) -> Option<&mut Thread> {
        let index = id.index();
        if index >= MAX_THREADS {
            return None;
        }
        Some(&mut self.threads[index])
    }

    fn pick_next_ready(&mut self) -> Option<ThreadId> {
        let mut priority = 0usize;
        while priority < PRIORITY_LEVELS {
            let bits = self.ready[priority];
            if bits != 0 {
                let start = self.rr_cursor[priority] as usize % MAX_THREADS;
                let upper = bits & (!0u64 << start);
                let selected = if upper != 0 {
                    upper.trailing_zeros() as usize
                } else {
                    bits.trailing_zeros() as usize
                };
                self.ready[priority] &= !(1u64 << selected);
                self.rr_cursor[priority] = ((selected + 1) % MAX_THREADS) as u8;
                return Some(ThreadId(selected as u16));
            }
            priority += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(scheduler: &mut Scheduler, priority: u8, context: usize) -> ThreadId {
        let id = scheduler.reserve(priority, ThreadKind::Kernel).unwrap();
        assert!(scheduler.publish(id, context, 0, 0, 0, 0));
        id
    }

    fn idle(scheduler: &mut Scheduler) -> ThreadId {
        let id = scheduler.reserve(PRIORITY_IDLE, ThreadKind::Idle).unwrap();
        assert!(scheduler.publish(id, 0, 0, 0, 0, 0));
        assert!(scheduler.set_idle(id));
        id
    }

    #[test]
    fn highest_priority_wins() {
        let mut scheduler = Scheduler::new();
        let low = ready(&mut scheduler, 3, 0x30);
        let high = ready(&mut scheduler, 0, 0x10);
        let mid = ready(&mut scheduler, 2, 0x20);
        assert_eq!(scheduler.start(), Some(high));
        assert_eq!(scheduler.state(low), Some(ThreadState::Ready));
        assert_eq!(scheduler.state(mid), Some(ThreadState::Ready));
    }

    #[test]
    fn same_priority_round_robins() {
        let mut scheduler = Scheduler::new();
        let first = ready(&mut scheduler, 1, 0x10);
        let second = ready(&mut scheduler, 1, 0x20);
        let idle = idle(&mut scheduler);
        assert_eq!(scheduler.start(), Some(first));
        assert_eq!(scheduler.preempt(0x11), Some(second));
        assert_eq!(scheduler.preempt(0x21), Some(first));
        assert_eq!(scheduler.current(), Some(first));
        assert_eq!(scheduler.ticks(), 0);
        // The idle thread is not selected while either worker is runnable.
        let _ = idle;
    }

    #[test]
    fn blocking_current_switches_immediately() {
        let mut scheduler = Scheduler::new();
        let worker = ready(&mut scheduler, 1, 0x10);
        let idle = idle(&mut scheduler);
        assert_eq!(scheduler.start(), Some(worker));
        assert_eq!(scheduler.block_current_and_switch(0x11), Some(idle));
        assert_eq!(scheduler.state(worker), Some(ThreadState::Blocked));
        assert!(scheduler.wake(worker));
        assert_eq!(scheduler.preempt(0x30), Some(worker));
        assert_eq!(scheduler.context(worker), Some(0x11));
    }

    #[test]
    fn idle_runs_when_workers_block_or_exit() {
        let mut scheduler = Scheduler::new();
        let worker = ready(&mut scheduler, 1, 0x10);
        let idle = idle(&mut scheduler);
        assert_eq!(scheduler.start(), Some(worker));
        assert!(scheduler.block_current());
        assert_eq!(scheduler.preempt(0x11), Some(idle));
        assert!(scheduler.wake(worker));
        assert_eq!(scheduler.preempt(0x20), Some(worker));
    }

    #[test]
    fn dead_current_is_not_requeued() {
        let mut scheduler = Scheduler::new();
        let first = ready(&mut scheduler, 1, 0x10);
        let second = ready(&mut scheduler, 1, 0x20);
        let idle = idle(&mut scheduler);
        assert_eq!(scheduler.start(), Some(first));
        assert!(scheduler.mark_dead(first));
        assert_eq!(scheduler.preempt(0x11), Some(second));
        assert_eq!(scheduler.state(first), Some(ThreadState::Dead));
        assert!(scheduler.mark_dead(second));
        let next = scheduler.preempt(0x21);
        assert_eq!(next, Some(idle));
        // Dead slots remain accounted for but are never selected again.
        assert_eq!(scheduler.used_threads(), 3);
    }

    #[test]
    fn tick_marks_reschedule_and_counts() {
        let mut scheduler = Scheduler::new();
        let worker = ready(&mut scheduler, 1, 0x10);
        let _idle = idle(&mut scheduler);
        assert_eq!(scheduler.start(), Some(worker));
        assert!(!scheduler.need_resched());
        assert_eq!(scheduler.tick(), 1);
        assert!(scheduler.need_resched());
        assert_eq!(scheduler.tick(), 2);
        assert_eq!(scheduler.ticks(), 2);
        assert_eq!(scheduler.preempt(0x11), Some(worker));
        assert!(!scheduler.need_resched());
    }

    #[test]
    fn capacity_is_bounded() {
        let mut scheduler = Scheduler::new();
        for index in 0..MAX_THREADS {
            let id = scheduler
                .reserve(1, ThreadKind::Kernel)
                .expect("slot should exist");
            assert_eq!(id.index(), index);
        }
        assert!(scheduler.reserve(1, ThreadKind::Kernel).is_none());
    }
}
