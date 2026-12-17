//! Fixed-capacity wait queues for blocking kernel objects.
//!
//! A waiter is a scheduler-internal `ThreadId` that has been marked blocked.
//! Queue operations do not change scheduler state except through the explicit
//! `wake_one`/`wake_all` helpers, which make the waiter runnable again. The
//! caller is responsible for doing the `block_current_and_switch` after pushing
//! itself, and for holding the object's lock across the state change.

use crate::sched::{SchedulerN, ThreadId};

const EMPTY_WAITER: ThreadId = ThreadId::INVALID;

/// A FIFO wait queue with no heap allocation. `N` waiters is a fixed policy
/// choice per object, not an ABI constant.
pub struct WaitQueue<const N: usize> {
    waiters: [ThreadId; N],
    head: usize,
    len: usize,
}

impl<const N: usize> WaitQueue<N> {
    pub const fn new() -> WaitQueue<N> {
        WaitQueue {
            waiters: [EMPTY_WAITER; N],
            head: 0,
            len: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn is_full(&self) -> bool {
        self.len == N
    }

    pub fn contains(&self, id: ThreadId) -> bool {
        (0..self.len).any(|offset| self.waiters[(self.head + offset) % N] == id)
    }

    /// Append a waiter. Rejects duplicates and a full queue.
    pub fn push(&mut self, id: ThreadId) -> bool {
        if !id.is_valid() || self.len == N || self.contains(id) {
            return false;
        }
        let index = (self.head + self.len) % N;
        self.waiters[index] = id;
        self.len += 1;
        true
    }

    /// Remove and return the oldest waiter.
    pub fn pop(&mut self) -> Option<ThreadId> {
        if self.len == 0 {
            return None;
        }
        let id = self.waiters[self.head];
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some(id)
    }

    /// Remove a specific waiter, preserving FIFO order of the rest.
    pub fn remove(&mut self, id: ThreadId) -> bool {
        let offset =
            match (0..self.len).find(|&offset| self.waiters[(self.head + offset) % N] == id) {
                Some(offset) => offset,
                None => return false,
            };
        let mut index = offset;
        while index + 1 < self.len {
            let current = (self.head + index) % N;
            let next = (self.head + index + 1) % N;
            self.waiters[current] = self.waiters[next];
            index += 1;
        }
        self.len -= 1;
        true
    }

    /// Pop waiters until one is successfully marked runnable.
    pub fn wake_one<const M: usize>(&mut self, scheduler: &mut SchedulerN<M>) -> Option<ThreadId> {
        while let Some(id) = self.pop() {
            if scheduler.wake(id) {
                return Some(id);
            }
        }
        None
    }

    /// Wake every queued waiter that is still blocked.
    pub fn wake_all<const M: usize>(&mut self, scheduler: &mut SchedulerN<M>) -> usize {
        let mut woken = 0;
        while let Some(id) = self.pop() {
            if scheduler.wake(id) {
                woken += 1;
            }
        }
        woken
    }
}

impl<const N: usize> Default for WaitQueue<N> {
    fn default() -> WaitQueue<N> {
        WaitQueue::new()
    }
}

#[cfg(test)]
mod tests {
    use super::WaitQueue;
    use crate::sched::{Scheduler, ThreadId, ThreadKind, ThreadState};

    fn ready(scheduler: &mut Scheduler, priority: u8, context: usize) -> ThreadId {
        let id = scheduler.reserve(priority, ThreadKind::Kernel).unwrap();
        assert!(scheduler.publish(id, context, 0, 0, 0, 0));
        id
    }

    fn id(slot: u16) -> ThreadId {
        ThreadId::from_parts(slot, 1).unwrap()
    }

    fn idle(scheduler: &mut Scheduler) -> ThreadId {
        let id = scheduler.reserve(7, ThreadKind::Idle).unwrap();
        assert!(scheduler.publish(id, 0x99, 0, 0, 0, 0));
        assert!(scheduler.set_idle(id));
        id
    }

    #[test]
    fn queue_is_fifo_unique_and_bounded() {
        let mut queue = WaitQueue::<3>::new();
        let a = id(1);
        let b = id(2);
        let c = id(3);
        assert!(queue.push(a));
        assert!(!queue.push(a));
        assert!(queue.push(b));
        assert!(queue.push(c));
        assert!(queue.is_full());
        assert!(!queue.push(id(4)));
        assert_eq!(queue.len(), 3);
        assert_eq!(queue.pop(), Some(a));
        assert_eq!(queue.pop(), Some(b));
        assert_eq!(queue.pop(), Some(c));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn remove_preserves_order() {
        let mut queue = WaitQueue::<4>::new();
        let a = id(1);
        let b = id(2);
        let c = id(3);
        assert!(queue.push(a));
        assert!(queue.push(b));
        assert!(queue.push(c));
        assert!(queue.remove(b));
        assert!(!queue.remove(b));
        assert_eq!(queue.pop(), Some(a));
        assert_eq!(queue.pop(), Some(c));
        assert_eq!(queue.len(), 0);
    }

    #[test]
    fn wake_one_and_wake_all_use_scheduler_block_state() {
        let mut scheduler = Scheduler::new();
        let first = ready(&mut scheduler, 1, 0x10);
        let second = ready(&mut scheduler, 1, 0x20);
        let idle = idle(&mut scheduler);
        let mut queue = WaitQueue::<4>::new();
        assert_eq!(scheduler.start(), Some(first));
        assert_eq!(scheduler.block_current_and_switch(0x11), Some(second));
        assert!(queue.push(first));
        assert_eq!(scheduler.block_current_and_switch(0x21), Some(idle));
        assert!(queue.push(second));
        assert_eq!(scheduler.state(first), Some(ThreadState::Blocked));
        assert_eq!(scheduler.state(second), Some(ThreadState::Blocked));
        assert_eq!(queue.wake_one(&mut scheduler), Some(first));
        assert_eq!(queue.len(), 1);
        assert_eq!(scheduler.preempt(0x30), Some(first));
        assert_eq!(scheduler.block_current_and_switch(0x31), Some(idle));
        assert_eq!(queue.wake_all(&mut scheduler), 1);
        assert_eq!(queue.len(), 0);
        assert_eq!(scheduler.state(second), Some(ThreadState::Ready));
    }
}
