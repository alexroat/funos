//! x86_64 early boot.
//!
//! Entry is in 32-bit protected mode with paging off, supplied either by a
//! Multiboot2 loader or by QEMU's PVH direct-boot path. The assembly below
//! builds an identity map for the first 4 GiB using 2 MiB pages, enters long
//! mode, and calls the Rust boot function. M2 replaces this bootstrap map.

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

.section .note.pvh, "a", @note
.align 4
    .long 4
    .long 8
    .long 18
    .asciz "Xen"
    .long _start
    .long 0

.section .bss.page_tables, "aw", @nobits
.align 4096
pml4:
    .skip 4096
pdpt:
    .skip 4096
pd0:
    .skip 4096 * 4

.section .rodata
.align 8
gdt64:
    .quad 0
    .quad 0x00AF9A000000FFFF
    .quad 0x00CF92000000FFFF
gdt64_end:
gdt64_desc:
    .short gdt64_end - gdt64 - 1
    .long gdt64

.section .text.boot, "ax"
.code32
.global _start
.type _start, @function
_start:
    cli
    cld
    # Preserve the handoff argument in EBP while page tables are built.
    mov ebp, eax
    mov esi, ebx

    # Clear pml4 + pdpt + four page directories (six pages).
    mov edi, offset pml4
    xor eax, eax
    mov ecx, 6144
    rep stosd

    # PML4[0] -> PDPT.
    mov eax, offset pdpt
    or eax, 3
    mov dword ptr [pml4], eax

    # PDPT[0..3] -> four page directories, covering 4 GiB.
    mov eax, offset pd0
    or eax, 3
    xor ebx, ebx
    mov ecx, 4
fill_pdpt:
    mov dword ptr [pdpt + ebx], eax
    add eax, 4096
    add ebx, 8
    loop fill_pdpt

    # 2048 contiguous 2 MiB identity-mapped pages: 0 .. 4 GiB.
    mov edi, offset pd0
    mov eax, 0x83
    mov ecx, 2048
fill_pd:
    mov dword ptr [edi], eax
    mov dword ptr [edi + 4], 0
    add eax, 0x200000
    add edi, 8
    loop fill_pd

    # Enable PAE, clear CR0.EM, set CR0.MP. SSE is not used by the current
    # target (soft-float), but leave the architectural bits in a sane state.
    mov eax, cr0
    and eax, 0xFFFFFFFB
    or eax, 2
    mov cr0, eax
    mov eax, cr4
    or eax, 0x620
    mov cr4, eax

    mov eax, offset pml4
    mov cr3, eax

    mov ecx, 0xC0000080
    rdmsr
    or eax, 0x100
    wrmsr

    mov eax, cr0
    or eax, 0x80010000
    mov cr0, eax

    lgdt [gdt64_desc]
    # Far jump through a 32-bit code segment to our 64-bit code segment.
    .byte 0xEA
    .long long_mode
    .short 0x0008

.code64
long_mode:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    xor eax, eax
    mov fs, ax
    mov gs, ax

    lea rsp, [rip + __stack_top]
    mov edi, ebp
    # RSI already holds the boot-info pointer from the 32-bit entry.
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
    // SAFETY: the Multiboot2/PVH boot contract guarantees `info` points to the
    // boot structure described by `magic` (or by the PVH start magic).
    let boot_info = unsafe { boot::parse_x86_64(magic, info as u64) };
    crate::kernel_main(boot_info)
}

/// Replace the M1 bootstrap identity map with the W^X kernel mapping.
/// M2.2 currently does this for x86_64 only; other targets follow later.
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
    let flags: u64;
    // SAFETY: CLI is the architectural local interrupt mask. PUSHFQ/POP only
    // touches this function's stack slot.
    unsafe {
        asm!(
            "pushfq",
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
        if flags as u64 & (1 << 9) != 0 {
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
    // SAFETY: CPUID leaf 1 is available on every x86_64 target; the initial
    // APIC id is in EBX[31:24].
    let id = unsafe { core::arch::x86_64::__cpuid(1) }.ebx;
    ((id >> 24) & 0xff) as u64
}
