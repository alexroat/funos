//! x86_32 early boot.
//!
//! The image carries both a Multiboot2 header (primary protocol) and a
//! Multiboot1 header (QEMU direct boot). Entry is 32-bit protected mode with
//! paging off. M1 uses a flat identity space; M2 introduces page tables.

use core::arch::asm;

use capax_abi::{CpuStartMethod, MAX_CPUS};

use crate::boot;

mod apic;

core::arch::global_asm!(include_str!("x86_32/ap.S"));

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
    call capax_boot

1:
    cli
    hlt
    jmp 1b
.size _start, . - _start
"#
);

#[no_mangle]
pub extern "C" fn capax_boot(magic: u32, info: u32) -> ! {
    super::x86_serial::serial_init();
    // SAFETY: the Multiboot2/Multiboot1 boot contract guarantees `info` points
    // to the boot structure described by `magic`.
    let boot_info = unsafe { boot::parse_x86_32(magic, info as u64) };
    crate::kernel_main(boot_info)
}

const AP_STACK_SIZE: usize = 16 * 1024;
const AP_STACK_TABLE: usize = 256;

#[repr(align(4096))]
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct ApStack([u8; AP_STACK_SIZE]);

static mut AP_STACKS: [ApStack; MAX_CPUS] = [ApStack([0; AP_STACK_SIZE]); MAX_CPUS];
static mut AP_STACK_TOPS: [u32; AP_STACK_TABLE] = [0; AP_STACK_TABLE];

extern "C" {
    static x86_32_ap_trampoline_start: u8;
    static x86_32_ap_trampoline_end: u8;
    fn x86_32_ap_entry();
}

#[no_mangle]
pub extern "C" fn x86_32_secondary_entry(apic_id: u32) -> ! {
    mmu::enable_secondary_cpu();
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

/// Bring up APs with INIT/SIPI through the BSP local APIC.
pub fn start_secondary_cpus(info: &capax_abi::BootInfo) {
    if info.cpu_start != CpuStartMethod::Apic || info.cpus().len() <= 1 {
        return;
    }
    if !mmu::map_lapic_fixmap() {
        panic!("x86_32: failed to map LAPIC fixmap");
    }
    let stacks = unsafe { core::ptr::addr_of!(AP_STACKS) } as usize;
    let tops = unsafe { core::ptr::addr_of_mut!(AP_STACK_TOPS) } as *mut u32;
    let mut index = 0usize;
    while index < info.cpus().len() {
        let hardware_id = info.cpus()[index].hardware_id as usize;
        if hardware_id < AP_STACK_TABLE {
            let top = (stacks + (index + 1) * AP_STACK_SIZE) as u32;
            // SAFETY: the table index is validated and private BSS.
            unsafe {
                tops.add(hardware_id).write(top);
            }
        }
        index += 1;
    }
    let start = unsafe { core::ptr::addr_of!(x86_32_ap_trampoline_start) } as usize;
    let end = unsafe { core::ptr::addr_of!(x86_32_ap_trampoline_end) } as usize;
    if end <= start || end - start > 4096 {
        panic!("x86_32: AP trampoline does not fit in one page");
    }
    let entry = x86_32_ap_entry as unsafe extern "C" fn() as usize as u32;
    // SAFETY: the first 1 MiB is reserved; 0x8000 is the SIPI vector page.
    unsafe {
        core::ptr::write_bytes(0x8000 as *mut u8, 0, 4096);
        core::ptr::copy_nonoverlapping(start as *const u8, 0x8000 as *mut u8, end - start);
        (0x8f30 as *mut u32).write_volatile(tops as u32);
        (0x8f34 as *mut u32).write_volatile(entry);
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

#[cfg(feature = "sched-smoke")]
pub fn send_reschedule_ipi(cpu: usize) {
    let apic_id = crate::percpu::hardware_id(cpu).unwrap_or(cpu as u64) as u32;
    apic::send_ipi(apic_id, apic::IPC_VECTOR as u8);
}

#[cfg(feature = "smp-sched-smoke")]
pub fn run_smp_sched_smoke() {
    crate::sched::run_smp_sched_smoke()
}

/// Replace the M1 flat paging-off execution model with a W^X PAE mapping.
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
pub use super::x86_serial::serial_try_read_byte;

pub fn cpu_hardware_id() -> u64 {
    // SAFETY: CPUID leaf 1 is available on the target CPUs; the initial APIC
    // id is in EBX[31:24].
    let id = unsafe { core::arch::x86::__cpuid(1) }.ebx;
    ((id >> 24) & 0xff) as u64
}
