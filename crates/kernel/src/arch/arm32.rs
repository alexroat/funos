//! arm32 early boot for QEMU virt.
//!
//! QEMU direct-boots the ELF at 0x40000000 and passes the DTB pointer in r2.
//! The MMU and caches are off. The entry stub clears BSS, establishes a stack,
//! and calls Rust in ARM mode.

use core::arch::asm;

use funos_abi::Arch;

pub(crate) mod mmu;
#[cfg(feature = "sched-smoke")]
pub mod sched;
#[cfg(feature = "user-smoke")]
mod user;

core::arch::global_asm!(
    r#"
.section .text.boot, "ax"
.arm
.global _start
.type _start, %function
_start:
    cpsid aif
    ldr r4, =__bss_start
    ldr r5, =__bss_end
    mov r6, #0
1:
    cmp r4, r5
    strlo r6, [r4], #4
    blo 1b

    ldr sp, =__stack_top
    mov r0, r2
    bl funos_boot
2:
    wfi
    b 2b
.size _start, . - _start
"#
);

#[no_mangle]
pub extern "C" fn funos_boot(dtb: u32) -> ! {
    super::arm_serial::serial_init();
    // Real ARM bootloaders pass the DTB pointer in r2. QEMU's ELF direct boot
    // does not populate that register, so fall back to the QEMU virt layout
    // where the DTB sits at the RAM base below the kernel image.
    let dtb = if dtb == 0 {
        crate::platform::qemu_virt::DTB_FALLBACK
    } else {
        dtb as u64
    };
    // SAFETY: `dtb` is either the bootloader-supplied device tree pointer or
    // the QEMU virt fallback; the parser validates the blob header before use.
    let info = unsafe { crate::boot::parse_arm(dtb, Arch::Arm32) };
    crate::kernel_main(info)
}

/// Replace the MMU-off boot view with the W^X kernel mapping.
pub fn protect_kernel_memory(info: &funos_abi::BootInfo) {
    mmu::enable_kernel_wx(info);
}

/// M2.3 feature-gated user-mode smoke path. Called after boot OK.
#[cfg(feature = "user-smoke")]
pub fn run_user_smoke() {
    user::run();
}

/// M2.4 feature-gated scheduler/timer preemption smoke path.
#[cfg(feature = "sched-smoke")]
pub fn run_sched_smoke() {
    crate::sched::run_smoke();
}

/// M2.5 feature-gated user-task exit/fault smoke path.
#[cfg(feature = "task-smoke")]
pub fn run_task_smoke() {
    user::run_task_smoke();
}

/// Save CPSR and mask IRQs.
pub fn interrupts_disable() -> usize {
    let flags: u32;
    // SAFETY: reading CPSR and setting I are privileged operations.
    unsafe {
        asm!(
            "mrs {0}, cpsr",
            out(reg) flags,
            options(nomem, nostack, preserves_flags),
        );
        asm!("cpsid i", options(nomem, nostack, preserves_flags));
    }
    flags as usize
}

/// Restore the IRQ mask state saved by `interrupts_disable`.
pub fn interrupts_restore(flags: usize) {
    // SAFETY: this only toggles the CPSR I bit on the current CPU.
    unsafe {
        if flags as u32 & (1 << 7) != 0 {
            asm!("cpsid i", options(nomem, nostack, preserves_flags));
        } else {
            asm!("cpsie i", options(nomem, nostack, preserves_flags));
        }
    }
}

pub use super::arm_serial::{halt_forever, serial_init, serial_putc};

/// M2.5 feature-gated multi-task address-space isolation path.
#[cfg(feature = "task-multi-smoke")]
pub fn run_task_multi_smoke() {
    user::run_task_multi_smoke();
}

/// M2.5 feature-gated user-timer preemption path.
#[cfg(feature = "task-timer-smoke")]
pub fn run_task_timer_smoke() {
    user::run_task_timer_smoke();
}

/// M2.5 feature-gated local TLB-shootdown path.
#[cfg(feature = "task-tlb-smoke")]
pub fn run_task_tlb_smoke() {
    user::run_task_tlb_smoke();
}

/// M2.5 feature-gated scheduler/address-space stress path.
#[cfg(feature = "task-stress-smoke")]
pub fn run_task_stress_smoke() {
    user::run_task_stress_smoke();
}

#[cfg(feature = "task-smoke")]
pub fn vm_teardown_self_test() -> bool {
    user::vm_teardown_self_test()
}

#[cfg(feature = "task-smoke")]
pub use super::arm_serial::serial_try_read_byte;

pub fn cpu_hardware_id() -> u64 {
    let mpidr: u32;
    // SAFETY: MPIDR is a read-only ARMv7 identification register.
    unsafe {
        core::arch::asm!(
            "mrc p15, 0, {0}, c0, c0, 5",
            out(reg) mpidr,
            options(nomem, nostack, preserves_flags),
        );
    }
    (mpidr & 0xff) as u64
}
