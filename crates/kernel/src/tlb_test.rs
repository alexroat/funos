//! Test-only TLB-shootdown harness.
//!
//! A user task loops while touching its stack page. After a few timer ticks the
//! timer hook unmaps that stack page in the user root, performs the local TLB
//! shootdown, and resumes the task. A correct implementation faults on the next
//! stack access; a stale TLB entry would let the task continue.

use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static TARGET: AtomicUsize = AtomicUsize::new(0);
static TICKS: AtomicUsize = AtomicUsize::new(0);
static ARMED: AtomicBool = AtomicBool::new(false);
static FIRED: AtomicBool = AtomicBool::new(false);

pub fn arm(target: usize) {
    TARGET.store(target, Ordering::Release);
    TICKS.store(0, Ordering::Release);
    FIRED.store(false, Ordering::Release);
    ARMED.store(true, Ordering::Release);
}

pub fn after_tick(root: usize) {
    if !ARMED.load(Ordering::Acquire) {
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
    if root != 0 && crate::arch::unmap_user_page(root, target) {
        crate::arch::tlb_shootdown(root, target, 4096);
        FIRED.store(true, Ordering::Release);
        crate::console::print(format_args!("funos: tlb shootdown va={:#x}\n", target));
    } else {
        crate::console::print(format_args!(
            "funos: tlb shootdown failed va={:#x}\n",
            target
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
