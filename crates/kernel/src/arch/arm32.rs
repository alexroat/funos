//! arm32 early boot for QEMU virt and the Allwinner H3 board target.
//!
//! QEMU direct-boots the ELF and (on virt) passes the DTB pointer in r2. The
//! MMU and caches are off. The entry stub clears BSS, establishes a stack, and
//! calls Rust in ARM mode. The `board-h3` feature selects the H3 platform and a
//! synthetic BootInfo until H3 device-tree/initrd boot is implemented.

use core::arch::asm;

#[cfg(not(feature = "board-h3"))]
use capax_abi::Arch;
use capax_abi::CpuStartMethod;

core::arch::global_asm!(include_str!("arm32/ap.S"));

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
    bl capax_boot
2:
    wfi
    b 2b
.size _start, . - _start
"#
);

#[no_mangle]
pub extern "C" fn capax_boot(dtb: u32) -> ! {
    super::arm_serial::serial_init();
    #[cfg(feature = "board-h3")]
    let info = {
        let _ = dtb;
        crate::platform::allwinner_h3::boot_info()
    };
    #[cfg(not(feature = "board-h3"))]
    let info = {
        // Real ARM bootloaders pass the DTB pointer in r2. QEMU's ELF direct
        // boot does not populate that register, so fall back to the QEMU virt
        // layout where the DTB sits at the RAM base below the kernel image.
        let dtb = if dtb == 0 {
            crate::platform::board::DTB_FALLBACK
        } else {
            dtb as u64
        };
        // SAFETY: `dtb` is either the bootloader-supplied device tree pointer
        // or the QEMU virt fallback; the parser validates the blob header.
        unsafe { crate::boot::parse_arm(dtb, Arch::Arm32) }
    };
    crate::kernel_main(info)
}

const PSCI_CPU_ON_32: u32 = 0x8400_0003;

extern "C" {
    fn arm32_psci_call(function: u32, arg0: u32, arg1: u32, arg2: u32) -> i32;
    fn arm32_secondary_entry();
}

#[cfg(feature = "user-smoke")]
extern "C" {
    static arm32_irq_stacks: u8;
}

#[cfg(feature = "user-smoke")]
const IRQ_STACK_SIZE: usize = 16 * 1024;

/// Install the executing CPU's dedicated IRQ-mode stack. Must run in SVC mode
/// with interrupts masked; the IRQ handler executes in IRQ mode.
#[cfg(feature = "user-smoke")]
pub fn init_local_irq_stack() {
    let cpu = crate::percpu::current_index().unwrap_or(0);
    let base = unsafe { core::ptr::addr_of!(arm32_irq_stacks) } as usize;
    let top = base + (cpu + 1) * IRQ_STACK_SIZE;
    // SAFETY: banked SP_irq is private to this CPU; callers are in SVC mode
    // with interrupts masked, and the array has MAX_CPUS slots.
    unsafe {
        core::arch::asm!(
            "cps #0x12",
            "mov sp, {top}",
            "cps #0x13",
            top = in(reg) top,
            options(nomem, nostack, preserves_flags),
        );
    }
}

fn psci_cpu_on(target: u32, entry: u32, context: u32) -> i32 {
    // SAFETY: QEMU virt advertises the HVC PSCI conduit; the target MPIDR,
    // entry and context are identity-mapped physical values.
    unsafe { arm32_psci_call(PSCI_CPU_ON_32, target, entry, context) }
}

/// Rust entry for a PSCI-started AP. The assembly stub already selected the
/// per-CPU stack and passed the BootInfo CPU index.
#[no_mangle]
pub extern "C" fn arm32_secondary_entry_rust(index: usize) -> ! {
    #[cfg(feature = "user-smoke")]
    init_local_irq_stack();
    mmu::enable_secondary_cpu();
    #[cfg(feature = "sched-smoke")]
    {
        user::install_vectors();
        sched::init_secondary_gic();
        sched::start_secondary_timer();
    }
    crate::console::print(format_args!("capax: cpu {} online\n", index));
    let _ = crate::percpu::mark_online(index);
    #[cfg(feature = "sched-smoke")]
    {
        crate::sched::start_secondary_cpu(index)
    }
    #[cfg(not(feature = "sched-smoke"))]
    loop {
        // SAFETY: the AP is parked with interrupts masked in this increment.
        unsafe {
            core::arch::asm!("wfi", options(nomem, nostack, preserves_flags));
        }
    }
}

/// Bring up APs with PSCI CPU_ON over the QEMU virt HVC conduit.
pub fn start_secondary_cpus(info: &capax_abi::BootInfo) {
    #[cfg(feature = "user-smoke")]
    init_local_irq_stack();
    if info.cpu_start != CpuStartMethod::Psci || info.cpus().len() <= 1 {
        return;
    }
    #[cfg(feature = "sched-smoke")]
    {
        sched::init_gic_distributor();
    }
    let boot_index = crate::percpu::boot_index();
    let boot_id = cpu_hardware_id();
    let entry = arm32_secondary_entry as unsafe extern "C" fn() as usize as u32;
    let mut expected = crate::percpu::online_count();
    let mut index = 0usize;
    while index < info.cpus().len() {
        let cpu = info.cpus()[index];
        if index != boot_index && cpu.hardware_id != boot_id {
            let result = psci_cpu_on(cpu.hardware_id as u32, entry, index as u32);
            if result == 0 {
                expected += 1;
            } else {
                crate::console::print(format_args!(
                    "capax: cpu {} start failed ret={}\n",
                    index, result
                ));
            }
        }
        index += 1;
    }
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
    sched::send_sgi(cpu);
}

#[cfg(feature = "smp-sched-smoke")]
pub fn run_smp_sched_smoke() {
    crate::sched::run_smp_sched_smoke()
}

/// Replace the MMU-off boot view with the W^X kernel mapping.
pub fn protect_kernel_memory(info: &capax_abi::BootInfo) {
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
