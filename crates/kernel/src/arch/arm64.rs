//! arm64 early boot for QEMU virt.
//!
//! QEMU direct-boots the ELF at 0x40000000 and passes the DTB pointer in x0.
//! The MMU is off. The stub enables FP/SIMD (so target defaults are safe),
//! clears BSS, establishes a stack, and calls Rust at EL1.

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
.global _start
.type _start, %function
_start:
    msr daifset, #0xf
    mrs x1, cpacr_el1
    orr x1, x1, #(3 << 20)
    msr cpacr_el1, x1
    isb

    mov x19, x0
    ldr x1, =__bss_start
    ldr x2, =__bss_end
    mov x3, #0
1:
    cmp x1, x2
    b.hs 2f
    str x3, [x1], #8
    b 1b
2:
    ldr x1, =__stack_top
    mov sp, x1
    mov x0, x19
    bl funos_boot
3:
    wfe
    b 3b
.size _start, . - _start
"#
);

#[no_mangle]
pub extern "C" fn funos_boot(dtb: u64) -> ! {
    super::arm_serial::serial_init();
    // Real ARM bootloaders pass the DTB pointer in x0. QEMU's ELF direct boot
    // does not populate that register, so fall back to the QEMU virt layout
    // where the DTB sits at the RAM base below the kernel image.
    let dtb = if dtb == 0 {
        crate::platform::qemu_virt::DTB_FALLBACK
    } else {
        dtb
    };
    // SAFETY: `dtb` is either the bootloader-supplied device tree pointer or
    // the QEMU virt fallback; the parser validates the blob header before use.
    let info = unsafe { crate::boot::parse_arm(dtb, Arch::Arm64) };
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

/// Save DAIF and mask all architectural interrupt classes.
pub fn interrupts_disable() -> usize {
    let flags: u64;
    // SAFETY: DAIF is the architectural local interrupt mask.
    unsafe {
        asm!(
            "mrs {0}, daif",
            out(reg) flags,
            options(nomem, nostack, preserves_flags),
        );
        asm!(
            "msr daifset, #0xf",
            options(nomem, nostack, preserves_flags),
        );
    }
    flags as usize
}

/// Restore the DAIF mask state saved by `interrupts_disable`.
pub fn interrupts_restore(flags: usize) {
    // SAFETY: writing DAIF restores the local exception-mask bits.
    unsafe {
        asm!(
            "msr daif, {0}",
            in(reg) flags as u64,
            options(nomem, nostack, preserves_flags),
        );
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

/// M3.3 init smoke: load the init ELF from the arm64 initrd boot module.
#[cfg(feature = "init-smoke")]
pub fn run_init_smoke() -> ! {
    user::run_init_smoke();
}

/// Load a static user ELF into a private address space. M3.3b2 uses this for
/// initrd children; the ELF loader is shared with the init path.
#[cfg(feature = "task-smoke")]
pub fn load_user_image(bytes: &[u8]) -> Option<(usize, u64)> {
    user::load_user_image(bytes)
}

#[cfg(feature = "task-smoke")]
pub fn vm_teardown_self_test() -> bool {
    user::vm_teardown_self_test()
}

#[cfg(feature = "task-smoke")]
pub use super::arm_serial::serial_try_read_byte;
