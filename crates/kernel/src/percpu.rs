//! Minimal per-CPU bring-up state for the M3.5 SMP gate.
//!
//! M3.5a discovered CPU topology; this module tracks which CPUs have actually
//! entered the kernel. AP bring-up and per-CPU scheduler state build on it.
//! The online set is a fixed atomic bitmask because MAX_CPUS is small and the
//! early bootstrap must not allocate.

use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use funos_abi::{BootInfo, MAX_CPUS};

static ONLINE: AtomicU32 = AtomicU32::new(0);
static BOOT_INDEX: AtomicUsize = AtomicUsize::new(usize::MAX);

/// Match the executing CPU to the BootInfo topology and mark it online.
pub fn init(info: &BootInfo) {
    let current = crate::arch::cpu_hardware_id();
    let mut boot = 0usize;
    let mut index = 0usize;
    while index < info.cpus().len() {
        if info.cpus()[index].hardware_id == current {
            boot = index;
            break;
        }
        index += 1;
    }
    BOOT_INDEX.store(boot, Ordering::Release);
    let _ = mark_online(boot);
}

pub fn boot_index() -> usize {
    BOOT_INDEX.load(Ordering::Acquire)
}

/// Mark a CPU line as online. Returns true only for the first caller.
pub fn mark_online(index: usize) -> bool {
    if index >= MAX_CPUS {
        return false;
    }
    let bit = 1u32 << index;
    ONLINE.fetch_or(bit, Ordering::AcqRel) & bit == 0
}

pub fn online_count() -> usize {
    ONLINE.load(Ordering::Acquire).count_ones() as usize
}
