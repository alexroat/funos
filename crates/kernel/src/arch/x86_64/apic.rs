//! Minimal local-APIC operations for x86_64 SMP bring-up.
//!
//! The QEMU pc machine exposes the legacy xAPIC MMIO page at 0xFEE00000.
//! This module enables the BSP APIC for INIT/SIPI delivery and keeps the
//! legacy PIC path (LINT0 ExtINT) working while the scheduler uses PIT.

use core::arch::asm;
use core::sync::atomic::{AtomicBool, Ordering};

const LAPIC_BASE: u64 = 0xFEE0_0000;
#[cfg(feature = "sched-smoke")]
const REG_EOI: u32 = 0x0b0;
const REG_SVR: u32 = 0x0f0;
const REG_TPR: u32 = 0x080;
#[cfg(feature = "sched-smoke")]
const REG_LVT_TIMER: u32 = 0x320;
#[cfg(feature = "sched-smoke")]
const REG_TIMER_INIT: u32 = 0x380;
#[cfg(feature = "sched-smoke")]
const REG_TIMER_DIVIDE: u32 = 0x3e0;
const REG_ICR_LOW: u32 = 0x300;
#[cfg(feature = "sched-smoke")]
const REG_ICR_HIGH: u32 = 0x310;
const REG_LVT_LINT0: u32 = 0x350;
const REG_LVT_LINT1: u32 = 0x360;

const ICR_DELIVERY_STATUS: u32 = 1 << 12;
const ICR_INIT_ALL_EXCLUDING_SELF: u32 = 0x000c_4500;
const ICR_SIPI_ALL_EXCLUDING_SELF: u32 = 0x000c_4600;
#[cfg(feature = "sched-smoke")]
const TIMER_VECTOR: u32 = 0x20;
#[cfg(feature = "sched-smoke")]
pub(crate) const IPC_VECTOR: u32 = 0x21;
#[cfg(feature = "sched-smoke")]
const TIMER_PERIODIC: u32 = 1 << 17;
// QEMU's xAPIC timer counts virtual nanoseconds at divide-by-1. 10 ms at
// 100 Hz is therefore 10,000,000 counts on QEMU's implementation.
#[cfg(feature = "sched-smoke")]
const TIMER_INITIAL_COUNT_100HZ: u32 = 10_000_000;

static ENABLED: AtomicBool = AtomicBool::new(false);

fn read32(reg: u32) -> u32 {
    // SAFETY: the LAPIC MMIO page is identity-mapped by the kernel/direct map.
    unsafe { ((LAPIC_BASE + reg as u64) as *const u32).read_volatile() }
}

fn write32(reg: u32, value: u32) {
    // SAFETY: same LAPIC MMIO mapping contract as read32.
    unsafe { ((LAPIC_BASE + reg as u64) as *mut u32).write_volatile(value) }
}

fn outb(port: u16, value: u8) {
    // SAFETY: port I/O is the intended x86 mechanism for the PIC/PIT/post port.
    unsafe {
        asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Wait for the APIC ICR delivery-status bit to clear.
pub fn wait_icr_idle() {
    let mut spins = 0u32;
    while read32(REG_ICR_LOW) & ICR_DELIVERY_STATUS != 0 {
        spins = spins.wrapping_add(1);
        if spins == 0 {
            return;
        }
        core::hint::spin_loop();
    }
}

/// Enable the BSP local APIC while preserving PIC delivery through LINT0.
pub fn init_bsp() {
    write32(REG_LVT_LINT0, 0x0000_0700); // ExtINT, unmasked
    write32(REG_LVT_LINT1, 0x0000_0400); // NMI, unmasked
    let svr = read32(REG_SVR);
    write32(REG_SVR, svr | 0x0000_01ff);
    write32(REG_TPR, 0);
    ENABLED.store(true, Ordering::Release);
}

/// Enable the local APIC on a secondary CPU; PIC virtual-wire inputs are
/// masked because APs use the LAPIC timer and IPIs only.
#[cfg(feature = "sched-smoke")]
pub fn init_ap() {
    write32(REG_LVT_LINT0, 0x0001_0000);
    write32(REG_LVT_LINT1, 0x0001_0000);
    let svr = read32(REG_SVR);
    write32(REG_SVR, svr | 0x0000_01ff);
    write32(REG_TPR, 0);
    ENABLED.store(true, Ordering::Release);
}

/// Start a periodic 100 Hz LAPIC timer on a secondary CPU.
#[cfg(feature = "sched-smoke")]
pub fn start_periodic_timer() {
    write32(REG_TIMER_DIVIDE, 0);
    write32(REG_LVT_TIMER, TIMER_PERIODIC | TIMER_VECTOR);
    write32(REG_TIMER_INIT, TIMER_INITIAL_COUNT_100HZ);
}

/// Send a fixed-vector IPI to one APIC id.
#[cfg(feature = "sched-smoke")]
pub fn send_ipi(apic_id: u32, vector: u8) {
    wait_icr_idle();
    write32(REG_ICR_HIGH, (apic_id & 0xff) << 24);
    write32(REG_ICR_LOW, vector as u32);
}

/// Send INIT to every AP (all excluding self).
pub fn send_init_all_excluding_self() {
    wait_icr_idle();
    write32(REG_ICR_LOW, ICR_INIT_ALL_EXCLUDING_SELF);
}

/// Send a startup IPI to every AP (all excluding self).
pub fn send_sipi_all_excluding_self(vector: u8) {
    wait_icr_idle();
    write32(REG_ICR_LOW, ICR_SIPI_ALL_EXCLUDING_SELF | vector as u32);
}

/// Acknowledge an interrupt at the local APIC when it is enabled.
#[cfg(feature = "sched-smoke")]
pub fn eoi() {
    if ENABLED.load(Ordering::Acquire) {
        write32(REG_EOI, 0);
    }
}

/// Short I/O-port delay; no interrupts required.
pub fn delay(iterations: u32) {
    let mut index = 0u32;
    while index < iterations {
        outb(0x80, 0);
        index = index.wrapping_add(1);
    }
}
