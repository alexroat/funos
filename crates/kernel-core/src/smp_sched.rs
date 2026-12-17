//! Per-CPU scheduler with a shared thread object table.
//!
//! `ThreadTable` owns global thread metadata. Each CPU has its own `RunQueue`,
//! current-thread selection, idle thread, and tick state. A thread is pinned to
//! one CPU in this increment; wakeups enqueue it back on that CPU and migration
//! is a later M3.5 step.

#![forbid(unsafe_code)]

use crate::runqueue::RunQueue;
use crate::thread::{ThreadId, ThreadKind, ThreadResources, ThreadState, ThreadTable};

const MAX_SMP_CPUS: usize = funos_abi::MAX_CPUS;

/// Global thread metadata plus one run queue per CPU.
pub struct SmpScheduler<const N: usize, const C: usize> {
    threads: ThreadTable<N>,
    cpus: [RunQueue; C],
}

impl<const N: usize, const C: usize> SmpScheduler<N, C> {
    pub const fn new() -> SmpScheduler<N, C> {
        SmpScheduler {
            threads: ThreadTable::new(),
            cpus: [RunQueue::new(); C],
        }
    }

    /// Reserve a thread slot for a specific CPU. A subsequent `publish_on`
    /// places it on that CPU's ready queue.
    pub fn reserve_on(&mut self, cpu: usize, priority: u8, kind: ThreadKind) -> Option<ThreadId> {
        if cpu >= C {
            return None;
        }
        let id = self.threads.reserve(priority, kind)?;
        if !self.threads.set_cpu(id, cpu) {
            self.threads.mark_dead(id);
            return None;
        }
        Some(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn publish_on(
        &mut self,
        cpu: usize,
        id: ThreadId,
        context: usize,
        stack_top: u64,
        entry: usize,
        arg: usize,
        address_space: usize,
    ) -> bool {
        if cpu >= C || self.threads.state(id) != Some(ThreadState::Reserved) {
            return false;
        }
        if !self.threads.set_cpu(id, cpu) {
            return false;
        }
        if !self
            .threads
            .publish(id, context, stack_top, entry, arg, address_space)
        {
            return false;
        }
        match self.threads.priority(id) {
            Some(priority) => self.cpus[cpu].enqueue(id, priority),
            None => false,
        }
    }

    pub fn set_idle(&mut self, cpu: usize, id: ThreadId) -> bool {
        if cpu >= C
            || self.threads.kind(id) != Some(ThreadKind::Idle)
            || self.threads.cpu(id) != Some(cpu)
        {
            return false;
        }
        self.cpus[cpu].set_idle(id);
        true
    }

    pub fn start(&mut self, cpu: usize) -> Option<ThreadId> {
        self.cpus.get_mut(cpu)?.start(&mut self.threads)
    }

    pub fn preempt(&mut self, cpu: usize, context: usize) -> Option<ThreadId> {
        self.cpus.get_mut(cpu)?.preempt(&mut self.threads, context)
    }

    pub fn tick(&mut self, cpu: usize) -> u64 {
        self.cpus
            .get_mut(cpu)
            .map(|queue| queue.tick())
            .unwrap_or(0)
    }

    pub fn current(&self, cpu: usize) -> Option<ThreadId> {
        self.cpus.get(cpu).and_then(|queue| queue.current())
    }

    pub fn idle(&self, cpu: usize) -> Option<ThreadId> {
        self.cpus.get(cpu).and_then(|queue| queue.idle())
    }

    pub fn ticks(&self, cpu: usize) -> u64 {
        self.cpus.get(cpu).map(|queue| queue.ticks()).unwrap_or(0)
    }

    pub fn need_resched(&self, cpu: usize) -> bool {
        self.cpus
            .get(cpu)
            .map(|queue| queue.need_resched())
            .unwrap_or(false)
    }

    /// Block the current thread on a CPU without switching away yet.
    pub fn block_current(&mut self, cpu: usize) -> bool {
        let current = match self.current(cpu) {
            Some(id) => id,
            None => return false,
        };
        self.threads.set_state(current, ThreadState::Blocked)
    }

    pub fn block_current_and_switch(&mut self, cpu: usize, context: usize) -> Option<ThreadId> {
        if !self.block_current(cpu) {
            return None;
        }
        self.preempt(cpu, context)
    }

    pub fn exit_current(&mut self, cpu: usize) -> bool {
        match self.current(cpu) {
            Some(id) => self.mark_dead(id),
            None => false,
        }
    }

    /// Wake a blocked thread on the CPU that owns it.
    pub fn wake(&mut self, id: ThreadId) -> bool {
        let cpu = match self.threads.cpu(id) {
            Some(cpu) if cpu < C => cpu,
            _ => return false,
        };
        match self.threads.wake(id) {
            Some(priority) => self.cpus[cpu].enqueue(id, priority),
            None => false,
        }
    }

    pub fn mark_dead(&mut self, id: ThreadId) -> bool {
        let cpu = self.threads.cpu(id);
        if !self.threads.mark_dead(id) {
            return false;
        }
        if let Some(cpu) = cpu {
            if cpu < C {
                self.cpus[cpu].remove_ready(id);
            }
        }
        true
    }

    /// Reclaim one dead thread that is no CPU's current or idle thread.
    pub fn reclaim_one_dead(&mut self) -> Option<ThreadResources> {
        if C > MAX_SMP_CPUS {
            return None;
        }
        let mut excluded = [None; 2 * MAX_SMP_CPUS];
        let mut index = 0usize;
        while index < C {
            excluded[index * 2] = self.current(index);
            excluded[index * 2 + 1] = self.idle(index);
            index += 1;
        }
        let id = self.threads.first_dead_excluding_any(&excluded)?;
        let cpu = self.threads.cpu(id)?;
        let resources = self.threads.reclaim(id)?;
        if cpu < C {
            self.cpus[cpu].remove_ready(id);
        }
        Some(resources)
    }

    pub fn reclaim(&mut self, id: ThreadId) -> Option<ThreadResources> {
        let cpu = self.threads.cpu(id)?;
        let resources = self.threads.reclaim(id)?;
        if cpu < C {
            self.cpus[cpu].remove_ready(id);
        }
        Some(resources)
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

    pub fn cpu(&self, id: ThreadId) -> Option<usize> {
        self.threads.cpu(id)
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

    pub fn used_threads(&self) -> usize {
        self.threads.used_threads()
    }
}

impl<const N: usize, const C: usize> Default for SmpScheduler<N, C> {
    fn default() -> SmpScheduler<N, C> {
        SmpScheduler::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::thread::PRIORITY_IDLE;

    fn ready_on(scheduler: &mut SmpScheduler<8, 2>, cpu: usize, context: usize) -> ThreadId {
        let id = scheduler
            .reserve_on(cpu, 1, ThreadKind::Kernel)
            .expect("thread slot");
        assert!(scheduler.publish_on(cpu, id, context, 0, 0, 0, 0));
        id
    }

    fn idle_on(scheduler: &mut SmpScheduler<8, 2>, cpu: usize) -> ThreadId {
        let id = scheduler
            .reserve_on(cpu, PRIORITY_IDLE, ThreadKind::Idle)
            .expect("idle slot");
        assert!(scheduler.publish_on(cpu, id, 0, 0, 0, 0, 0));
        assert!(scheduler.set_idle(cpu, id));
        id
    }

    #[test]
    fn cpus_have_independent_current_threads() {
        let mut scheduler = SmpScheduler::<8, 2>::new();
        let cpu0 = ready_on(&mut scheduler, 0, 0x10);
        let cpu1 = ready_on(&mut scheduler, 1, 0x20);
        assert_eq!(scheduler.start(0), Some(cpu0));
        assert_eq!(scheduler.start(1), Some(cpu1));
        assert_eq!(scheduler.current(0), Some(cpu0));
        assert_eq!(scheduler.current(1), Some(cpu1));
        assert_eq!(scheduler.context(cpu0), Some(0x10));
        assert_eq!(scheduler.cpu(cpu1), Some(1));
    }

    #[test]
    fn wake_enqueues_on_owner_cpu() {
        let mut scheduler = SmpScheduler::<8, 2>::new();
        let worker = ready_on(&mut scheduler, 1, 0x10);
        let idle = idle_on(&mut scheduler, 1);
        assert_eq!(scheduler.start(1), Some(worker));
        assert!(scheduler.block_current(1));
        assert_eq!(scheduler.preempt(1, 0x11), Some(idle));
        assert!(scheduler.wake(worker));
        assert_eq!(scheduler.preempt(1, 0x30), Some(worker));
        assert_eq!(scheduler.current(0), None);
    }

    #[test]
    fn reclaimer_skips_current_and_idle_on_every_cpu() {
        let mut scheduler = SmpScheduler::<8, 2>::new();
        let cpu0 = ready_on(&mut scheduler, 0, 0x10);
        let idle0 = idle_on(&mut scheduler, 0);
        let cpu1 = ready_on(&mut scheduler, 1, 0x20);
        let idle1 = idle_on(&mut scheduler, 1);
        assert_eq!(scheduler.start(0), Some(cpu0));
        assert_eq!(scheduler.start(1), Some(cpu1));
        assert!(scheduler.mark_dead(cpu0));
        assert!(scheduler.mark_dead(cpu1));
        assert_eq!(scheduler.reclaim_one_dead(), None);
        assert_eq!(scheduler.preempt(0, 0x11), Some(idle0));
        assert_eq!(scheduler.preempt(1, 0x21), Some(idle1));
        let first = scheduler.reclaim_one_dead();
        let second = scheduler.reclaim_one_dead();
        assert!(first.is_some());
        assert!(second.is_some());
        assert!(scheduler.reclaim_one_dead().is_none());
    }

    #[test]
    fn per_cpu_round_robin_queues_are_independent() {
        let mut scheduler = SmpScheduler::<8, 2>::new();
        let a0 = ready_on(&mut scheduler, 0, 0x10);
        let b0 = ready_on(&mut scheduler, 0, 0x20);
        let a1 = ready_on(&mut scheduler, 1, 0x30);
        let b1 = ready_on(&mut scheduler, 1, 0x40);
        assert_eq!(scheduler.start(0), Some(a0));
        assert_eq!(scheduler.start(1), Some(a1));
        assert_eq!(scheduler.preempt(0, 0x11), Some(b0));
        assert_eq!(scheduler.preempt(1, 0x31), Some(b1));
        assert_eq!(scheduler.preempt(0, 0x21), Some(a0));
        assert_eq!(scheduler.preempt(1, 0x41), Some(a1));
    }
}
