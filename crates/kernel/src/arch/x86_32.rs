//! x86_32 early boot.
//!
//! The image carries both a Multiboot2 header (primary protocol) and a
//! Multiboot1 header (QEMU direct boot). Entry is 32-bit protected mode with
//! paging off. M1 uses a flat identity space; M2 introduces page tables.

use core::arch::asm;

use crate::boot;

pub(crate) mod mmu;
#[cfg(feature = "sched-smoke")]
pub mod sched;
#[cfg(feature = "user-smoke")]
mod user;

core::arch::global_asm!(
    r#"
.section .multiboot2, "a"
.align 8
mb2_header_start:
    .long 0xE85250D6
    .long 0
    .long mb2_header_end - mb2_header_start
    .long -(0xE85250D6 + 0 + (mb2_header_end - mb2_header_start))
mb2_header_end:
    .short 0
    .short 0
    .long 8

.section .multiboot, "a"
.align 4
mb1_header_start:
    .long 0x1BADB002
    .long 0x0000009B
    .long -(0x1BADB002 + 0x0000009B)
mb1_header_end:

.section .text.boot, "ax"
.code32
.global _start
.type _start, @function
_start:
    cli
    cld
    mov esp, offset __stack_top
    # Stack alignment for the i386 SysV call: 8 bytes of padding, then the two
    # cdecl arguments (magic in EAX, info in EBX), then CALL.
    sub esp, 8
    push ebx
    push eax
    call funos_boot

1:
    cli
    hlt
    jmp 1b
.size _start, . - _start
"#
);

#[no_mangle]
pub extern "C" fn funos_boot(magic: u32, info: u32) -> ! {
    super::x86_serial::serial_init();
    // SAFETY: the Multiboot2/Multiboot1 boot contract guarantees `info` points
    // to the boot structure described by `magic`.
    let boot_info = unsafe { boot::parse_x86_32(magic, info as u64) };
    crate::kernel_main(boot_info)
}

/// Replace the M1 flat paging-off execution model with a W^X PAE mapping.
pub fn protect_kernel_memory(_info: &funos_abi::BootInfo) {
    mmu::enable_kernel_wx();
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

/// Save the interrupt-enable flag and mask maskable interrupts.
pub fn interrupts_disable() -> usize {
    let flags: u32;
    // SAFETY: CLI masks local interrupts; the stack pair is immediately restored.
    unsafe {
        asm!(
            "pushfd",
            "pop {0}",
            "cli",
            out(reg) flags,
            options(nomem, preserves_flags),
        );
    }
    flags as usize
}

/// Restore the interrupt-enable state saved by `interrupts_disable`.
pub fn interrupts_restore(flags: usize) {
    // SAFETY: only the IF bit is restored; the current call path is privileged.
    unsafe {
        if flags as u32 & (1 << 9) != 0 {
            asm!("sti", options(nomem, nostack, preserves_flags));
        } else {
            asm!("cli", options(nomem, nostack, preserves_flags));
        }
    }
}

pub use super::x86_serial::{halt_forever, serial_init, serial_putc};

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
pub use super::x86_serial::serial_try_read_byte;

pub fn cpu_hardware_id() -> u64 {
    // SAFETY: CPUID leaf 1 is available on the target CPUs; the initial APIC
    // id is in EBX[31:24].
    let id = unsafe { core::arch::x86::__cpuid(1) }.ebx;
    ((id >> 24) & 0xff) as u64
}
