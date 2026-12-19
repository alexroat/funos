//! x86_64 early boot.
//!
//! Entry is in 32-bit protected mode with paging off, supplied either by a
//! Multiboot2 loader or by QEMU's PVH direct-boot path. The assembly below
//! builds an identity map for the first 4 GiB using 2 MiB pages, enters long
//! mode, and calls the Rust boot function. M2 replaces this bootstrap map.

use core::arch::asm;

use capax_abi::{CpuStartMethod, MAX_CPUS};

use crate::boot;

mod apic;
pub(crate) mod mmu;
mod pci;

core::arch::global_asm!(include_str!("x86_64/ap.S"));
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
.global x86_64_boot_pml4
x86_64_boot_pml4:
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
    call capax_boot

1:
    cli
    hlt
    jmp 1b
.size _start, . - _start
"#
);

const AP_STACK_SIZE: usize = 16 * 1024;
const AP_STACK_TABLE: usize = 256;

#[repr(align(4096))]
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct ApStack([u8; AP_STACK_SIZE]);

static mut AP_STACKS: [ApStack; MAX_CPUS] = [ApStack([0; AP_STACK_SIZE]); MAX_CPUS];
static mut AP_STACK_TOPS: [u64; AP_STACK_TABLE] = [0; AP_STACK_TABLE];

extern "C" {
    static x86_64_ap_trampoline_start: u8;
    static x86_64_ap_trampoline_end: u8;
    static x86_64_boot_pml4: u8;
    fn x86_64_ap_entry();
}

/// Rust entry for an INIT/SIPI-started CPU. The assembly trampoline selected a
/// stack indexed by the CPU's APIC id and switched to the kernel root.
#[no_mangle]
pub extern "C" fn x86_64_secondary_entry(apic_id: u64) -> ! {
    let index = crate::percpu::current_index().unwrap_or(apic_id as usize);
    #[cfg(feature = "sched-smoke")]
    {
        user::load_shared_gdt();
        user::load_shared_idt();
        user::load_shared_tss(index);
    }
    crate::console::print(format_args!("capax: cpu {} online\n", index));
    let _ = crate::percpu::mark_online(index);
    #[cfg(feature = "sched-smoke")]
    {
        apic::init_ap();
        apic::start_periodic_timer();
        crate::sched::start_secondary_cpu(index)
    }
    #[cfg(not(feature = "sched-smoke"))]
    loop {
        // SAFETY: the AP stays parked with interrupts masked in this increment.
        unsafe {
            asm!("cli", "hlt", options(nomem, nostack, preserves_flags));
        }
    }
}

#[no_mangle]
pub extern "C" fn capax_boot(magic: u32, info: u32) -> ! {
    super::x86_serial::serial_init();
    // SAFETY: the Multiboot2/PVH boot contract guarantees `info` points to the
    // boot structure described by `magic` (or by the PVH start magic).
    let mut boot_info = unsafe { boot::parse_x86_64(magic, info as u64) };
    pci::discover(&mut boot_info);
    crate::kernel_main(boot_info)
}

#[cfg(feature = "sched-smoke")]
pub fn send_reschedule_ipi(cpu: usize) {
    let apic_id = crate::percpu::hardware_id(cpu).unwrap_or(cpu as u64) as u32;
    apic::send_ipi(apic_id, apic::IPC_VECTOR as u8);
}

/// Bring up APs with INIT/SIPI through the BSP local APIC.
pub fn start_secondary_cpus(info: &capax_abi::BootInfo) {
    if info.cpu_start != CpuStartMethod::Apic || info.cpus().len() <= 1 {
        return;
    }
    let boot_pml4 = unsafe { core::ptr::addr_of!(x86_64_boot_pml4) } as usize as u64;
    let kernel_root = mmu::kernel_root_physical();
    if kernel_root == 0 {
        return;
    }
    let stacks = unsafe { core::ptr::addr_of!(AP_STACKS) } as usize;
    let tops = unsafe { core::ptr::addr_of_mut!(AP_STACK_TOPS) } as *mut u64;
    let mut index = 0usize;
    while index < info.cpus().len() {
        let hardware_id = info.cpus()[index].hardware_id as usize;
        if hardware_id < AP_STACK_TABLE {
            let top = (stacks + (index + 1) * AP_STACK_SIZE) as u64;
            // SAFETY: this BootInfo/table index was checked and the table is
            // private BSS; the AP reads it only after the SIPI below.
            unsafe {
                tops.add(hardware_id).write(top);
            }
        }
        index += 1;
    }

    let start = unsafe { core::ptr::addr_of!(x86_64_ap_trampoline_start) } as usize;
    let end = unsafe { core::ptr::addr_of!(x86_64_ap_trampoline_end) } as usize;
    if end <= start || end - start > 4096 {
        panic!("x86_64: AP trampoline does not fit in one page");
    }
    let entry = x86_64_ap_entry as unsafe extern "C" fn() as usize as u64;
    // SAFETY: the first 1 MiB is reserved by the frame allocator; 0x8000 is
    // the SIPI vector page and is not used by the kernel image.
    unsafe {
        core::ptr::write_bytes(0x8000 as *mut u8, 0, 4096);
        core::ptr::copy_nonoverlapping(start as *const u8, 0x8000 as *mut u8, end - start);
        (0x8f30 as *mut u64).write_volatile(boot_pml4);
        (0x8f38 as *mut u64).write_volatile(kernel_root);
        (0x8f40 as *mut u64).write_volatile(entry);
        (0x8f48 as *mut u64).write_volatile(tops as u64);
    }

    #[cfg(feature = "sched-smoke")]
    {
        // APs load these shared tables before enabling their own LAPIC/timer.
        user::init_gdt_tss();
        user::init_idt();
    }
    apic::init_bsp();
    apic::send_init_all_excluding_self();
    apic::delay(10_000);
    apic::send_sipi_all_excluding_self(0x08);
    apic::delay(1_000);
    apic::send_sipi_all_excluding_self(0x08);

    let expected = info.cpus().len();
    while crate::percpu::online_count() < expected {
        core::hint::spin_loop();
    }
    #[cfg(feature = "sched-smoke")]
    {
        let expected_aps = expected.saturating_sub(1);
        while crate::percpu::timer_ok_count() < expected_aps {
            core::hint::spin_loop();
        }
    }
}

/// Replace the M1 bootstrap identity map with the W^X kernel mapping.
/// M2.2 currently does this for x86_64 only; other targets follow later.
pub fn protect_kernel_memory(_info: &capax_abi::BootInfo) {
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

#[cfg(feature = "smp-sched-smoke")]
pub fn run_smp_sched_smoke() {
    crate::sched::run_smp_sched_smoke()
}

/// Cross-core user-mode smoke path: one user thread on every online CPU.
#[cfg(feature = "smp-user-smoke")]
pub fn run_smp_user_smoke() {
    user::run_smp_user_smoke();
}

/// Cross-core notification wakeup smoke path.
#[cfg(feature = "smp-ipc-smoke")]
pub fn run_smp_ipc_smoke() {
    user::run_smp_ipc_smoke();
}

/// Cross-core IRQ/TLB stress path.
#[cfg(feature = "smp-irq-tlb-smoke")]
pub fn run_smp_irq_tlb_smoke() {
    crate::sched::run_smp_irq_tlb_smoke()
}

/// Cross-core concurrent-initiator TLB stress path.
#[cfg(feature = "smp-tlb-multi-smoke")]
pub fn run_smp_tlb_multi_smoke() {
    crate::sched::run_smp_tlb_multi_smoke()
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

pub use super::x86_serial::{halt_forever, serial_putc};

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
pub fn load_user_image(bytes: &[u8]) -> Option<(usize, u64)> {
    user::load_user_image(bytes)
}

#[cfg(feature = "init-smoke")]
pub fn run_init_smoke() -> ! {
    user::run_init_smoke();
}

#[cfg(feature = "task-smoke")]
pub use super::x86_serial::serial_try_read_byte;

pub fn cpu_hardware_id() -> u64 {
    // SAFETY: CPUID leaf 1 is available on every x86_64 target; the initial
    // APIC id is in EBX[31:24].
    let id = unsafe { core::arch::x86_64::__cpuid(1) }.ebx;
    ((id >> 24) & 0xff) as u64
}
