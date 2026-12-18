//! Cross-core TLB shootdown rendezvous.
//!
//! One request is in flight at a time. The initiator publishes an address-space
//! root and range, performs the local invalidation, sends an IPI to every other
//! online CPU, and waits until each target has invalidated its own TLB and
//! acknowledged. The target side never takes the scheduler lock: it only reads
//! the request and calls the architecture invalidation routine.
//!
//! The request masks local interrupts for its whole critical section. Waiting
//! initiators poll the pending TLB IPI while spinning for the global request
//! lock, so timer/reschedule interrupts cannot preempt a holder and leave every
//! other initiator spinning forever.

use core::sync::atomic::{AtomicUsize, Ordering};

use funos_abi::MAX_CPUS;
use funos_kernel_core::sync::{SpinLock, SpinLockGuard};

static LOCK: SpinLock<()> = SpinLock::new(());
static ROOT: AtomicUsize = AtomicUsize::new(0);
static VADDR: AtomicUsize = AtomicUsize::new(0);
static LENGTH: AtomicUsize = AtomicUsize::new(0);
static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
static ACKS: AtomicUsize = AtomicUsize::new(0);
static MATCHED: AtomicUsize = AtomicUsize::new(0);
static MATCH_MASK: AtomicUsize = AtomicUsize::new(0);
static ACKED: [AtomicUsize; MAX_CPUS] = [
    AtomicUsize::new(0),
    AtomicUsize::new(0),
    AtomicUsize::new(0),
    AtomicUsize::new(0),
];

/// Result of one cross-core shootdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShootdownStats {
    pub acks: usize,
    pub matched: usize,
    pub matched_mask: usize,
}

fn acquire() -> SpinLockGuard<'static, ()> {
    loop {
        if let Some(guard) = LOCK.try_lock() {
            return guard;
        }
        // A CPU waiting for another shootdown must still acknowledge the
        // in-flight request even if its local interrupts are masked.
        crate::smp::poll_tlb_ipi();
        core::hint::spin_loop();
    }
}

/// Invalidate one root/range on every online CPU and wait for all acks.
pub fn shootdown(root: usize, vaddr: usize, length: usize) -> ShootdownStats {
    if length == 0 {
        return ShootdownStats {
            acks: 0,
            matched: 0,
            matched_mask: 0,
        };
    }
    let self_cpu = match crate::percpu::current_index() {
        Some(cpu) => cpu,
        None => {
            return ShootdownStats {
                acks: 0,
                matched: 0,
                matched_mask: 0,
            }
        }
    };
    // Disable interrupts before taking the request lock. A preempting timer or
    // reschedule IPI must not switch away while this CPU owns the global TLB
    // request state; waiters poll TLB IPIs explicitly in `acquire`.
    let flags = crate::arch::interrupts_disable();
    let guard = acquire();
    let old = SEQUENCE.load(Ordering::Relaxed);
    let mut sequence = old.wrapping_add(1);
    if sequence == 0 {
        sequence = 1;
    }
    ROOT.store(root, Ordering::Release);
    VADDR.store(vaddr, Ordering::Release);
    LENGTH.store(length, Ordering::Release);
    MATCHED.store(0, Ordering::Release);
    MATCH_MASK.store(0, Ordering::Release);
    ACKS.store(1, Ordering::Release);
    ACKED[self_cpu].store(sequence, Ordering::Release);
    SEQUENCE.store(sequence, Ordering::Release);
    core::sync::atomic::fence(Ordering::SeqCst);

    if crate::arch::tlb_shootdown(root, vaddr, length) {
        MATCHED.fetch_add(1, Ordering::AcqRel);
        MATCH_MASK.fetch_or(1usize << self_cpu, Ordering::AcqRel);
    }
    let online = crate::percpu::online_count();
    let mut cpu = 0usize;
    while cpu < MAX_CPUS {
        if cpu != self_cpu && crate::percpu::is_online(cpu) {
            crate::smp::send_tlb_shootdown_ipi(cpu);
        }
        cpu += 1;
    }
    while ACKS.load(Ordering::Acquire) < online {
        core::hint::spin_loop();
    }
    let stats = ShootdownStats {
        acks: ACKS.load(Ordering::Acquire),
        matched: MATCHED.load(Ordering::Acquire),
        matched_mask: MATCH_MASK.load(Ordering::Acquire),
    };
    // Release the request lock before restoring the caller's interrupt state.
    // A newly posted TLB IPI stays pending until interrupts are unmasked.
    drop(guard);
    crate::arch::interrupts_restore(flags);
    stats
}

/// Handle a TLB shootdown request on the executing CPU.
pub fn handle_target() {
    let sequence = SEQUENCE.load(Ordering::Acquire);
    if sequence == 0 {
        return;
    }
    let cpu = match crate::percpu::current_index() {
        Some(cpu) => cpu,
        None => return,
    };
    let previous = ACKED[cpu].load(Ordering::Acquire);
    if previous == sequence {
        return;
    }
    if ACKED[cpu]
        .compare_exchange(previous, sequence, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let root = ROOT.load(Ordering::Acquire);
    let vaddr = VADDR.load(Ordering::Acquire);
    let length = LENGTH.load(Ordering::Acquire);
    if crate::arch::tlb_shootdown(root, vaddr, length) {
        MATCHED.fetch_add(1, Ordering::AcqRel);
        MATCH_MASK.fetch_or(1usize << cpu, Ordering::AcqRel);
    }
    ACKS.fetch_add(1, Ordering::AcqRel);
}

/// Self-test: broadcast a shootdown for the current (kernel) root and require
/// every online CPU to acknowledge and execute its local invalidation path.
#[cfg(feature = "smp-sched-smoke")]
pub fn self_test() -> bool {
    let root = crate::arch::tlb_current_root();
    if root == 0 {
        return false;
    }
    let online = crate::percpu::online_count();
    let stats = shootdown(root, 0x1000, 4096);
    crate::console::print(format_args!(
        "funos: smp tlb acks={} matched={} mask={:#x} online={}\n",
        stats.acks, stats.matched, stats.matched_mask, online
    ));
    stats.acks == online && stats.matched == online
}
