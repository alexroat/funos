//! Test-only TLB-shootdown harness.
//!
//! A user task loops while touching its stack page. After a few timer ticks the
//! timer hook unmaps that stack page in the user root, performs the local TLB
//! shootdown, and resumes the task. A correct implementation faults on the next
//! stack access; a stale TLB entry would let the task continue.

use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static TARGET: AtomicUsize = AtomicUsize::new(0);
static TARGET_ROOT: AtomicUsize = AtomicUsize::new(0);
static TARGET_CPU: AtomicUsize = AtomicUsize::new(0);
static TICKS: AtomicUsize = AtomicUsize::new(0);
static ARMED: AtomicBool = AtomicBool::new(false);
static FIRED: AtomicBool = AtomicBool::new(false);

pub fn arm(root: usize, target: usize) {
    TARGET.store(target, Ordering::Release);
    TARGET_ROOT.store(root, Ordering::Release);
    TARGET_CPU.store(
        crate::percpu::current_index().unwrap_or(0),
        Ordering::Release,
    );
    TICKS.store(0, Ordering::Release);
    FIRED.store(false, Ordering::Release);
    ARMED.store(true, Ordering::Release);
}

pub fn after_tick(root: usize) {
    let target_root = TARGET_ROOT.load(Ordering::Acquire);
    if root == 0
        || root != target_root
        || crate::percpu::current_index() != Some(TARGET_CPU.load(Ordering::Acquire))
        || !ARMED.load(Ordering::Acquire)
    {
        return;
    }
    let ticks = TICKS.fetch_add(1, Ordering::AcqRel) + 1;
    if ticks < 5 {
        return;
    }
    if !ARMED.swap(false, Ordering::AcqRel) {
        return;
    }
    let target = TARGET.load(Ordering::Acquire);
    if root == target_root && crate::arch::unmap_user_page(target_root, target) {
        let stats = crate::sched::tlb_shootdown(target_root, target, 4096);
        FIRED.store(true, Ordering::Release);
        crate::console::print(format_args!(
            "funos: tlb shootdown va={:#x} acks={} matched={} mask={:#x}\n",
            target, stats.acks, stats.matched, stats.matched_mask
        ));
    } else {
        crate::console::print(format_args!(
            "funos: tlb shootdown failed va={:#x} root={:#x}\n",
            target, target_root
        ));
    }
}

/// True when a fault address lies in the test page after the shootdown.
pub fn fault_in_target(address: usize) -> bool {
    let target = TARGET.load(Ordering::Acquire);
    FIRED.load(Ordering::Acquire)
        && target != 0
        && address >= target
        && address < target.saturating_add(4096)
}
