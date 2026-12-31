//! Per-CPU ready queues and current-thread state.
//!
//! The run queue references thread objects from `thread::ThreadTable` but does
//! not own their metadata. This is the state that will become per-CPU when M3.5
//! enables secondary cores.

#![forbid(unsafe_code)]

use crate::thread::{ThreadId, ThreadState, ThreadTable, MAX_SCHEDULABLE_THREADS, PRIORITY_LEVELS};

/// One CPU's ready queues, round-robin cursors, current thread, and tick state.
#[derive(Clone, Copy, Debug)]
pub struct RunQueue {
    ready: [u64; PRIORITY_LEVELS],
    rr_cursor: [u8; PRIORITY_LEVELS],
    current: Option<ThreadId>,
    idle: Option<ThreadId>,
    ticks: u64,
    need_resched: bool,
}

impl RunQueue {
    pub const fn new() -> RunQueue {
        RunQueue {
            ready: [0; PRIORITY_LEVELS],
            rr_cursor: [0; PRIORITY_LEVELS],
            current: None,
            idle: None,
            ticks: 0,
            need_resched: false,
        }
    }

    pub fn current(&self) -> Option<ThreadId> {
        self.current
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

    pub fn mark_need_resched(&mut self) {
        self.need_resched = true;
    }

    pub fn set_idle(&mut self, id: ThreadId) {
        self.idle = Some(id);
    }

    pub fn tick(&mut self) -> u64 {
        self.ticks = self.ticks.wrapping_add(1);
        self.need_resched = true;
        self.ticks
    }

    pub fn enqueue(&mut self, id: ThreadId, priority: u8) -> bool {
        let priority = priority as usize;
        if priority >= PRIORITY_LEVELS || id.index() >= MAX_SCHEDULABLE_THREADS {
            return false;
        }
        self.ready[priority] |= 1u64 << id.index();
        true
    }

    pub fn remove_ready(&mut self, id: ThreadId) {
        for priority in 0..PRIORITY_LEVELS {
            self.ready[priority] &= !(1u64 << id.index());
        }
    }

    pub fn start<const N: usize>(&mut self, threads: &mut ThreadTable<N>) -> Option<ThreadId> {
        let next = self.pick_next_ready(threads)?;
        threads.set_state(next, ThreadState::Running);
        self.current = Some(next);
        Some(next)
    }

    /// Save the current context and select the next runnable thread. A running
    /// current thread is requeued; a Blocked/Dead current is not.
    pub fn preempt<const N: usize>(
        &mut self,
        threads: &mut ThreadTable<N>,
        context: usize,
    ) -> Option<ThreadId> {
        let current = self.current?;
        threads.set_context(current, context);
        if threads.state(current) == Some(ThreadState::Running) {
            threads.set_state(current, ThreadState::Ready);
            if let Some(priority) = threads.priority(current) {
                self.enqueue(current, priority);
            }
        }
        self.need_resched = false;
        let next = self.pick_next_ready(threads)?;
        threads.set_state(next, ThreadState::Running);
        self.current = Some(next);
        Some(next)
    }

    fn pick_next_ready<const N: usize>(&mut self, threads: &ThreadTable<N>) -> Option<ThreadId> {
        let width = core::cmp::min(N, MAX_SCHEDULABLE_THREADS);
        if width == 0 {
            return None;
        }
        for priority in 0..PRIORITY_LEVELS {
            let bits = self.ready[priority];
            if bits != 0 {
                let start = (self.rr_cursor[priority] as usize) % width;
                let upper = bits & (!0u64 << start);
                let selected = if upper != 0 {
                    upper.trailing_zeros() as usize
                } else {
                    bits.trailing_zeros() as usize
                };
                self.ready[priority] &= !(1u64 << selected);
                self.rr_cursor[priority] = ((selected + 1) % width) as u8;
                return threads.id_at(selected);
            }
        }
        None
    }
}

impl Default for RunQueue {
    fn default() -> RunQueue {
        RunQueue::new()
    }
}

#[cfg(test)]
mod tests {
    use super::RunQueue;
    use crate::thread::{ThreadId, ThreadKind, ThreadState, ThreadTable};

    fn ready(table: &mut ThreadTable<8>, priority: u8) -> ThreadId {
        let id = table.reserve(priority, ThreadKind::Kernel).unwrap();
        assert!(table.publish(id, 0, 0, 0, 0, 0));
        id
    }

    #[test]
    fn runqueue_selects_highest_priority() {
        let mut threads = ThreadTable::<8>::new();
        let low = ready(&mut threads, 3);
        let high = ready(&mut threads, 0);
        let mut queue = RunQueue::new();
        queue.enqueue(low, 3);
        queue.enqueue(high, 0);
        assert_eq!(queue.start(&mut threads), Some(high));
        assert_eq!(threads.state(high), Some(ThreadState::Running));
        // A runnable same-priority current thread is requeued and can win again.
        assert_eq!(queue.preempt(&mut threads, 0x10), Some(high));
        assert!(threads.mark_dead(high));
        queue.remove_ready(high);
        assert_eq!(queue.preempt(&mut threads, 0x11), Some(low));
    }

    #[test]
    fn runqueue_round_robins_same_priority() {
        let mut threads = ThreadTable::<8>::new();
        let first = ready(&mut threads, 1);
        let second = ready(&mut threads, 1);
        let mut queue = RunQueue::new();
        queue.enqueue(first, 1);
        queue.enqueue(second, 1);
        assert_eq!(queue.start(&mut threads), Some(first));
        assert_eq!(queue.preempt(&mut threads, 0x10), Some(second));
        assert_eq!(queue.preempt(&mut threads, 0x20), Some(first));
    }

    #[test]
    fn runqueue_keeps_metadata_in_thread_table() {
        let mut threads = ThreadTable::<4>::new();
        let worker = threads.reserve(1, ThreadKind::Kernel).unwrap();
        assert!(threads.publish(worker, 0x55, 0x1000, 0, 0, 0));
        let mut queue = RunQueue::new();
        assert!(queue.enqueue(worker, 1));
        assert_eq!(queue.start(&mut threads), Some(worker));
        assert_eq!(threads.context(worker), Some(0x55));
        assert_eq!(queue.current(), Some(worker));
        assert_eq!(queue.tick(), 1);
        assert!(queue.need_resched());
    }
}
