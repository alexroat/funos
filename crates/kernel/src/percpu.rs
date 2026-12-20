//! Minimal per-CPU bring-up state for the M3.5 SMP gate.
//!
//! M3.5a discovered CPU topology; this module tracks which CPUs have actually
//! entered the kernel. AP bring-up and per-CPU scheduler state build on it.
//! The online set is a fixed atomic bitmask because MAX_CPUS is small and the
//! early bootstrap must not allocate.

use core::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use capax_abi::{BootInfo, MAX_CPUS};

static ONLINE: AtomicU32 = AtomicU32::new(0);
static BOOT_INDEX: AtomicUsize = AtomicUsize::new(usize::MAX);
static CPU_COUNT: AtomicUsize = AtomicUsize::new(0);
static HARDWARE_IDS: [AtomicUsize; MAX_CPUS] = [
    AtomicUsize::new(0),
    AtomicUsize::new(0),
    AtomicUsize::new(0),
    AtomicUsize::new(0),
];
#[cfg_attr(not(target_arch = "aarch64"), allow(dead_code))]
static TICKS: [AtomicU32; MAX_CPUS] = [
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
];
static TIMER_OK: AtomicU32 = AtomicU32::new(0);
static MONOTONIC_TICKS: AtomicU32 = AtomicU32::new(0);
#[cfg(all(target_arch = "arm", feature = "sched-smoke"))]
static TIMER_ANNOUNCED: AtomicU32 = AtomicU32::new(0);

/// Match the executing CPU to the BootInfo topology and mark it online.
pub fn init(info: &BootInfo) {
    let current = crate::arch::cpu_hardware_id();
    let mut boot = 0usize;
    let mut index = 0usize;
    let count = if info.cpus().len() < MAX_CPUS {
        info.cpus().len()
    } else {
        MAX_CPUS
    };
    while index < count {
        HARDWARE_IDS[index].store(info.cpus()[index].hardware_id as usize, Ordering::Release);
        if info.cpus()[index].hardware_id == current {
            boot = index;
        }
        index += 1;
    }
    CPU_COUNT.store(count, Ordering::Release);
    BOOT_INDEX.store(boot, Ordering::Release);
    let _ = mark_online(boot);
}

/// Translate the executing CPU's hardware id back to its BootInfo index.
#[allow(dead_code)]
pub fn hardware_id(index: usize) -> Option<u64> {
    let count = CPU_COUNT.load(Ordering::Acquire);
    if index >= count {
        return None;
    }
    Some(HARDWARE_IDS[index].load(Ordering::Acquire) as u64)
}

#[allow(dead_code)]
pub fn current_index() -> Option<usize> {
    let current = crate::arch::cpu_hardware_id() as usize;
    let count = CPU_COUNT.load(Ordering::Acquire);
    let mut index = 0usize;
    while index < count {
        if HARDWARE_IDS[index].load(Ordering::Acquire) == current {
            return Some(index);
        }
        index += 1;
    }
    None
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

#[cfg_attr(
    not(all(feature = "smp-sched-smoke", target_arch = "aarch64")),
    allow(dead_code)
)]
pub fn is_online(index: usize) -> bool {
    index < MAX_CPUS && ONLINE.load(Ordering::Acquire) & (1u32 << index) != 0
}

pub fn online_count() -> usize {
    ONLINE.load(Ordering::Acquire).count_ones() as usize
}

/// Record one timer interrupt on a CPU and return its new tick count.
#[allow(dead_code)]
pub fn note_timer_tick(index: usize) -> u32 {
    if index >= MAX_CPUS {
        return 0;
    }
    TICKS[index].fetch_add(1, Ordering::Relaxed) + 1
}

/// Advance the global monotonic clock from CPU 0's 100 Hz timer.
#[allow(dead_code)]
pub fn note_monotonic_tick(index: usize) {
    if index == 0 {
        MONOTONIC_TICKS.fetch_add(1, Ordering::Relaxed);
    }
}

#[allow(dead_code)]
pub fn monotonic_ticks() -> u32 {
    MONOTONIC_TICKS.load(Ordering::Relaxed)
}

/// Mark a CPU's timer as having produced the required evidence ticks.
#[allow(dead_code)]
pub fn mark_timer_ok(index: usize) -> bool {
    if index >= MAX_CPUS {
        return false;
    }
    let bit = 1u32 << index;
    TIMER_OK.fetch_or(bit, Ordering::AcqRel) & bit == 0
}

pub fn timer_ok_count() -> usize {
    TIMER_OK.load(Ordering::Acquire).count_ones() as usize
}

/// Claim the one-time timer-ok announcement for an AP idle thread.
#[cfg(all(target_arch = "arm", feature = "sched-smoke"))]
pub fn claim_timer_announce(index: usize) -> bool {
    if index >= MAX_CPUS || TIMER_OK.load(Ordering::Acquire) & (1u32 << index) == 0 {
        return false;
    }
    TIMER_ANNOUNCED.fetch_or(1u32 << index, Ordering::AcqRel) & (1u32 << index) == 0
}
