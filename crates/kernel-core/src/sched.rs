//! Portable thread scheduler facade.
//!
//! Thread metadata lives in `thread::ThreadTable`; per-CPU ready/current/tick
//! state lives in `runqueue::RunQueue`. This facade keeps the existing scheduler
//! API used by the kernel and the M2 QEMU smoke tests stable while making the
//! object/queue split explicit.

#![forbid(unsafe_code)]

use crate::runqueue::RunQueue;
use crate::thread::ThreadTable;

pub use crate::thread::{
    ThreadId, ThreadKind, ThreadResources, ThreadState, MAX_SCHEDULABLE_THREADS, MAX_THREADS,
    NO_PROCESS, PRIORITY_IDLE, PRIORITY_LEVELS,
};

/// A configured thread table plus one CPU's run queue.
pub struct SchedulerN<const N: usize> {
    threads: ThreadTable<N>,
    runqueue: RunQueue,
}

/// Default scheduler capacity used by host tests and the legacy M2 smoke paths.
pub type Scheduler = SchedulerN<MAX_THREADS>;

impl<const N: usize> SchedulerN<N> {
    pub const fn new() -> SchedulerN<N> {
        SchedulerN {
            threads: ThreadTable::new(),
            runqueue: RunQueue::new(),
        }
    }

    pub fn reserve(&mut self, priority: u8, kind: ThreadKind) -> Option<ThreadId> {
        self.threads.reserve(priority, kind)
    }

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
        if !self
            .threads
            .publish(id, context, stack_top, entry, arg, address_space)
        {
            return false;
        }
        match self.threads.priority(id) {
            Some(priority) => self.runqueue.enqueue(id, priority),
            None => false,
        }
    }

    pub fn set_idle(&mut self, id: ThreadId) -> bool {
        if self.threads.kind(id) == Some(ThreadKind::Idle) {
            self.runqueue.set_idle(id);
            true
        } else {
            false
        }
    }

    pub fn start(&mut self) -> Option<ThreadId> {
        self.runqueue.start(&mut self.threads)
    }

    pub fn tick(&mut self) -> u64 {
        self.runqueue.tick()
    }

    pub fn preempt(&mut self, context: usize) -> Option<ThreadId> {
        self.runqueue.preempt(&mut self.threads, context)
    }

    pub fn current(&self) -> Option<ThreadId> {
        self.runqueue.current()
    }

    pub fn current_context(&self) -> Option<usize> {
        self.current().and_then(|id| self.context(id))
    }

    pub fn idle(&self) -> Option<ThreadId> {
        self.runqueue.idle()
    }

    pub fn ticks(&self) -> u64 {
        self.runqueue.ticks()
    }

    pub fn need_resched(&self) -> bool {
        self.runqueue.need_resched()
    }

    pub fn context(&self, id: ThreadId) -> Option<usize> {
        self.threads.context(id)
    }

    pub fn kind(&self, id: ThreadId) -> Option<ThreadKind> {
        self.threads.kind(id)
    }

    pub fn state(&self, id: ThreadId) -> Option<ThreadState> {
        self.threads.state(id)
    }

    pub fn priority(&self, id: ThreadId) -> Option<u8> {
        self.threads.priority(id)
    }

    pub fn stack_top(&self, id: ThreadId) -> Option<u64> {
        self.threads.stack_top(id)
    }

    pub fn entry(&self, id: ThreadId) -> Option<usize> {
        self.threads.entry(id)
    }

    pub fn arg(&self, id: ThreadId) -> Option<usize> {
        self.threads.arg(id)
    }

    pub fn address_space(&self, id: ThreadId) -> Option<usize> {
        self.threads.address_space(id)
    }

    pub fn process(&self, id: ThreadId) -> Option<usize> {
        self.threads.process(id)
    }

    pub fn set_process(&mut self, id: ThreadId, process: usize) -> bool {
        self.threads.set_process(id, process)
    }

    pub fn set_address_space(&mut self, id: ThreadId, address_space: usize) -> bool {
        self.threads.set_address_space(id, address_space)
    }

    pub fn set_context(&mut self, id: ThreadId, context: usize) -> bool {
        self.threads.set_context(id, context)
    }

    pub fn mark_dead(&mut self, id: ThreadId) -> bool {
        if self.threads.mark_dead(id) {
            self.runqueue.remove_ready(id);
            true
        } else {
            false
        }
    }

    pub fn exit_current(&mut self) -> bool {
        match self.runqueue.current() {
            Some(id) => self.mark_dead(id),
            None => false,
        }
    }

    pub fn block_current(&mut self) -> bool {
        match self.runqueue.current() {
            Some(id) => self.threads.set_state(id, ThreadState::Blocked),
            None => false,
        }
    }

    pub fn block_current_and_switch(&mut self, context: usize) -> Option<ThreadId> {
        if !self.block_current() {
            return None;
        }
        self.runqueue.preempt(&mut self.threads, context)
    }

    pub fn wake(&mut self, id: ThreadId) -> bool {
        match self.threads.wake(id) {
            Some(priority) => self.runqueue.enqueue(id, priority),
            None => false,
        }
    }

    /// Reclaim a dead thread that is no longer current or idle.
    pub fn reclaim(&mut self, id: ThreadId) -> Option<ThreadResources> {
        if self.runqueue.current() == Some(id) || self.runqueue.idle() == Some(id) {
            return None;
        }
        let resources = self.threads.reclaim(id)?;
        self.runqueue.remove_ready(id);
        Some(resources)
    }

    /// Reclaim one dead thread that is not current, for the kernel reaper.
    pub fn reclaim_one_dead(&mut self) -> Option<ThreadResources> {
        let current = self.runqueue.current();
        let id = self.threads.first_dead_excluding(current)?;
        if self.runqueue.idle() == Some(id) {
            return None;
        }
        let resources = self.threads.reclaim(id)?;
        self.runqueue.remove_ready(id);
        Some(resources)
    }

    pub fn used_threads(&self) -> usize {
        self.threads.used_threads()
    }
}

impl<const N: usize> Default for SchedulerN<N> {
    fn default() -> SchedulerN<N> {
        SchedulerN::new()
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
    #[test]
    fn reclaim_reuses_dead_slot_with_generation() {
        let mut scheduler = Scheduler::new();
        let worker = ready(&mut scheduler, 1, 0x10);
        let idle = idle(&mut scheduler);
        assert_eq!(scheduler.start(), Some(worker));
        assert!(scheduler.mark_dead(worker));
        assert!(scheduler.reclaim(worker).is_none());
        assert_eq!(scheduler.preempt(0x11), Some(idle));
        let resources = scheduler.reclaim_one_dead().unwrap();
        assert_eq!(resources.stack_top(), 0);
        let reused = scheduler.reserve(1, ThreadKind::Kernel).unwrap();
        assert_eq!(reused.index(), worker.index());
        assert_ne!(reused.generation(), worker.generation());
        assert_eq!(scheduler.state(worker), None);
    }

    #[test]
    fn capacity_is_configurable() {
        let mut scheduler = SchedulerN::<64>::new();
        for _ in 0..MAX_SCHEDULABLE_THREADS {
            assert!(scheduler.reserve(1, ThreadKind::Kernel).is_some());
        }
        assert!(scheduler.reserve(1, ThreadKind::Kernel).is_none());
    }
}
