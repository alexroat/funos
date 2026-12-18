//! Inter-processor interrupt routing for the SMP gate.
//!
//! The pending-bit router lives in `capax_kernel_core::smp`; this module sends
//! arm64 SGIs and turns a reschedule IPI into a per-CPU preemption.

#[cfg(any(
    target_arch = "aarch64",
    target_arch = "x86_64",
    target_arch = "x86",
    target_arch = "arm"
))]
use core::sync::atomic::{AtomicUsize, Ordering};

use capax_kernel_core::smp::{CpuId, IpiKind, PendingIpis};

static PENDING: PendingIpis = PendingIpis::new();
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "x86_64",
    target_arch = "x86",
    target_arch = "arm"
))]
static RESCHEDULE_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Post a reschedule IPI to one CPU and send the GIC SGI when the pending bit
/// transitions from clear to set.
pub fn send_reschedule_ipi(target: usize) -> bool {
    let cpu = match CpuId::new(target as u8) {
        Some(cpu) => cpu,
        None => return false,
    };
    if !PENDING.post(cpu, IpiKind::Reschedule) {
        return false;
    }
    crate::arch::send_reschedule_ipi(target);
    true
}

/// Post and send a TLB-shootdown IPI to one CPU.
pub fn send_tlb_shootdown_ipi(target: usize) -> bool {
    let cpu = match CpuId::new(target as u8) {
        Some(cpu) => cpu,
        None => return false,
    };
    if !PENDING.post(cpu, IpiKind::TlbShootdown) {
        return false;
    }
    crate::arch::send_reschedule_ipi(target);
    true
}

/// Poll a pending TLB IPI for the executing CPU; used while waiting for the
/// shootdown lock with interrupts possibly masked.
pub fn poll_tlb_ipi() {
    let index = match crate::percpu::current_index() {
        Some(index) => index,
        None => return,
    };
    let cpu = match CpuId::new(index as u8) {
        Some(cpu) => cpu,
        None => return,
    };
    if PENDING.is_pending(cpu, IpiKind::TlbShootdown)
        && PENDING.take_kind(cpu, IpiKind::TlbShootdown)
    {
        crate::tlb::handle_target();
    }
}

/// Handle an SGI on the executing CPU and return the trap frame to resume.
#[cfg(any(
    target_arch = "aarch64",
    target_arch = "x86_64",
    target_arch = "x86",
    target_arch = "arm"
))]
pub fn handle_ipi(frame: usize) -> usize {
    let index = match crate::percpu::current_index() {
        Some(index) => index,
        None => return frame,
    };
    let cpu = match CpuId::new(index as u8) {
        Some(cpu) => cpu,
        None => return frame,
    };
    let mask = PENDING.take(cpu);
    if mask & IpiKind::TlbShootdown.mask() != 0 {
        crate::tlb::handle_target();
    }
    if mask & IpiKind::Reschedule.mask() != 0 {
        RESCHEDULE_COUNT.fetch_add(1, Ordering::AcqRel);
        return crate::sched::reschedule_cpu(index, frame);
    }
    frame
}

#[cfg(all(
    any(
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "arm"
    ),
    feature = "smp-sched-smoke"
))]
pub fn reschedule_ipi_count() -> usize {
    RESCHEDULE_COUNT.load(Ordering::Acquire)
}
