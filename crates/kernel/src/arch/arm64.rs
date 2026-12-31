//! arm64 early boot for QEMU virt.
//!
//! QEMU direct-boots the ELF at 0x40000000 and passes the DTB pointer in x0.
//! The MMU is off. The stub enables FP/SIMD (so target defaults are safe),
//! clears BSS, establishes a stack, and calls Rust at EL1.

use core::arch::asm;

use capax_abi::{Arch, CpuStartMethod};

pub(crate) mod mmu;
#[cfg(feature = "sched-smoke")]
pub mod sched;
pub(crate) mod timer;
#[cfg(feature = "user-smoke")]
mod user;

core::arch::global_asm!(include_str!("arm64/ap.S"));

core::arch::global_asm!(
    r#"
.section .text.boot, "ax"
.global _start
.type _start, %function
_start:
    msr daifset, #0xf
    mrs x1, CurrentEL
    and x1, x1, #0xc
    cmp x1, #0x8
    b.ne .Lel1_entry
    // U-Boot may enter the kernel at EL2. Drop to EL1h and keep x0 (DTB).
    mov x2, #(1 << 31)
    msr hcr_el2, x2
    mrs x2, cnthctl_el2
    orr x2, x2, #3
    msr cnthctl_el2, x2
    msr cntvoff_el2, xzr
    mov x2, #0x3c5
    msr spsr_el2, x2
    adr x2, .Lel1_entry
    msr elr_el2, x2
    eret
.Lel1_entry:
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
    bl capax_boot
3:
    wfe
    b 3b
.size _start, . - _start
"#
);

core::arch::global_asm!(
    r#"
.section .bss, "aw", @nobits
.balign 4096
.global capax_secondary_stacks
capax_secondary_stacks:
    .skip 16384 * 4

.section .text, "ax"
.balign 4
.global arm64_secondary_entry
.type arm64_secondary_entry, %function
arm64_secondary_entry:
    msr daifset, #0xf
    msr spsel, #1
    mov x19, x0
    ldr x1, =capax_secondary_stacks
    add x2, x19, #1
    lsl x2, x2, #14
    add x3, x1, x2
    mov sp, x3
    mrs x1, cpacr_el1
    orr x1, x1, #(3 << 20)
    msr cpacr_el1, x1
    isb
    mov x0, x19
    bl capax_secondary_entry
1:
    wfe
    b 1b
.size arm64_secondary_entry, . - arm64_secondary_entry

.balign 4
.global arm64_psci_hvc_call
.type arm64_psci_hvc_call, %function
arm64_psci_hvc_call:
    hvc #0
    ret
.size arm64_psci_hvc_call, . - arm64_psci_hvc_call

.balign 4
.global arm64_psci_smc_call
.type arm64_psci_smc_call, %function
arm64_psci_smc_call:
    // SMC #0; emitted explicitly because the generic arm64-capax target does
    // not enable the optional EL3 assembler feature, while H618 PSCI uses SMC.
    .inst 0xd4000003
    ret
.size arm64_psci_smc_call, . - arm64_psci_smc_call
"#
);

extern "C" {
    fn arm64_secondary_entry();
    fn arm64_psci_hvc_call(function: u64, arg0: u64, arg1: u64, arg2: u64) -> i64;
    fn arm64_psci_smc_call(function: u64, arg0: u64, arg1: u64, arg2: u64) -> i64;
}

const PSCI_CPU_ON_64: u64 = 0xC400_0003;

fn psci_cpu_on(target: u64, entry: u64, context: u64) -> i64 {
    // SAFETY: QEMU virt uses HVC and H618 uses SMC; the target CPU and entry
    // are identity-mapped physical addresses.
    unsafe {
        core::arch::asm!("dsb ish", options(nostack, preserves_flags));
        if crate::platform::board::PSCI_USES_SMC {
            arm64_psci_smc_call(PSCI_CPU_ON_64, target, entry, context)
        } else {
            arm64_psci_hvc_call(PSCI_CPU_ON_64, target, entry, context)
        }
    }
}

/// Rust entry for a PSCI-started secondary CPU. The assembly trampoline has
/// already selected a per-CPU stack, enabled FP/SIMD, and passed the CPU index.
#[no_mangle]
pub extern "C" fn capax_secondary_entry(index: usize) -> ! {
    mmu::enable_secondary_cpu();
    install_ap_vectors();
    crate::console::print(format_args!("capax: cpu {} online\n", index));
    let _ = crate::percpu::mark_online(index);
    timer::init_local_ppi();
    timer::init_cpu_interface();
    timer::start_local_timer();
    #[cfg(feature = "sched-smoke")]
    {
        // The idle thread frame restores with interrupts unmasked. APs run
        // their own scheduler/run queue and timer preemption from here.
        crate::sched::start_secondary_cpu(index)
    }
    #[cfg(not(feature = "sched-smoke"))]
    {
        // SAFETY: unmask IRQ delivery only after vectors, GIC interface, and
        // the local timer are initialized.
        unsafe {
            core::arch::asm!("msr daifclr, #2", options(nomem, nostack, preserves_flags));
        }
        loop {
            // SAFETY: WFE is the architectural low-power wait instruction; timer
            // IRQs wake the CPU and are acknowledged by the AP vector handler.
            unsafe {
                core::arch::asm!("wfe", options(nomem, nostack, preserves_flags));
            }
        }
    }
}

extern "C" {
    static arm64_ap_vectors: u8;
}

fn install_ap_vectors() {
    // SAFETY: address of the 2 KiB-aligned AP vector table; no reference is
    // created. The table is linked into the kernel and mapped at EL1.
    let vectors = unsafe { core::ptr::addr_of!(arm64_ap_vectors) } as usize as u64;
    if vectors & 0x7ff != 0 {
        panic!("arm64: AP vector table is not 2 KiB aligned");
    }
    // SAFETY: VBAR_EL1 is an EL1 system register and the table is mapped.
    unsafe {
        core::arch::asm!(
            "msr vbar_el1, {0}",
            in(reg) vectors,
            options(nostack, preserves_flags),
        );
        core::arch::asm!("isb", options(nostack));
    }
}

const AP_TIMER_OK_TICKS: u32 = 3;

/// Minimal AP IRQ handler: acknowledge GIC interrupts and count local timer
/// ticks. APs do not enter the scheduler yet.
#[no_mangle]
pub extern "C" fn arm64_ap_irq_dispatch(frame: *mut u64) -> *mut u64 {
    let intid = timer::acknowledge_irq();
    if intid == timer::TIMER_IRQ {
        timer::rearm_local_timer();
        if let Some(index) = crate::percpu::current_index() {
            let ticks = crate::percpu::note_timer_tick(index);
            if ticks == AP_TIMER_OK_TICKS {
                // User threads on APs need the shared lower-EL vectors. Switch
                // before marking timer-ok so the boot CPU cannot create user
                // threads on this AP until the vector table is in place.
                #[cfg(all(feature = "user-smoke", feature = "sched-smoke"))]
                user::install_vectors();
                crate::console::print(format_args!("capax: cpu {} timer ok\n", index));
                let _ = crate::percpu::mark_timer_ok(index);
            }
            #[cfg(feature = "sched-smoke")]
            {
                return crate::sched::on_timer_cpu(index, frame as usize) as *mut u64;
            }
        }
    } else if intid == timer::RESCHEDULE_SGI {
        #[cfg(feature = "sched-smoke")]
        {
            return crate::smp::handle_ipi(frame as usize) as *mut u64;
        }
    }
    frame
}

fn valid_fdt(address: u64) -> bool {
    const FDT_MAGIC: u32 = 0xd00d_feed;
    let ram_base = crate::platform::board::RAM_BASE as u64;
    // U-Boot bootelf may pass argc as x0; reject pointers outside the board's
    // first 1 GiB before probing a word, otherwise a small integer would fault.
    if address < ram_base || address >= ram_base + 0x4000_0000 || address % 8 != 0 {
        return false;
    }
    // SAFETY: the candidate lies inside the board RAM window; the first word is
    // an FDT header only if the bootloader supplied a real device tree.
    let magic = unsafe { (address as *const u32).read_volatile() };
    magic == FDT_MAGIC
}

#[no_mangle]
pub extern "C" fn capax_boot(dtb: u64) -> ! {
    mmu::enable_early_identity_map();
    super::arm_serial::serial_init();
    // Real ARM bootloaders pass the DTB pointer in x0. QEMU's ELF direct boot
    // does not populate that register, and U-Boot's bootelf may pass argc
    // instead, so only accept x0 when it points at an FDT header and otherwise
    // use the board's fixed fallback address.
    let dtb = if dtb != 0 && valid_fdt(dtb) {
        dtb
    } else {
        crate::platform::board::DTB_FALLBACK
    };
    // SAFETY: `dtb` is either the bootloader-supplied device tree pointer or
    // the QEMU virt fallback; the parser validates the blob header before use.
    let info = unsafe { crate::boot::parse_arm(dtb, Arch::Arm64) };
    crate::kernel_main(info)
}

/// Replace the MMU-off boot view with the W^X kernel mapping.
pub fn protect_kernel_memory(info: &capax_abi::BootInfo) {
    mmu::enable_kernel_wx(info);
}

/// Hardware CPU identity exposed by the ARM MPIDR affinity-0 field for the
/// four-CPU QEMU virt topology.
pub fn cpu_hardware_id() -> u64 {
    let mpidr: u64;
    // SAFETY: MPIDR_EL1 is a read-only EL1 identification register.
    unsafe {
        asm!(
            "mrs {0}, mpidr_el1",
            out(reg) mpidr,
            options(nomem, nostack, preserves_flags),
        );
    }
    mpidr & 0xff
}

/// Start application processors after the boot CPU has installed the shared
/// kernel page tables. APs mark themselves online and park in WFE for M3.5b.
#[cfg(feature = "sched-smoke")]
pub fn send_reschedule_ipi(cpu: usize) {
    timer::send_reschedule_ipi(cpu);
}

pub fn start_secondary_cpus(info: &capax_abi::BootInfo) {
    if info.cpu_start != CpuStartMethod::Psci {
        return;
    }
    let boot_index = crate::percpu::boot_index();
    let boot_id = cpu_hardware_id();
    let entry = arm64_secondary_entry as unsafe extern "C" fn() as usize as u64;
    timer::init_distributor();
    let mut expected = crate::percpu::online_count();
    let mut expected_aps = 0usize;
    let mut index = 0usize;
    while index < info.cpus().len() {
        let cpu = info.cpus()[index];
        if index != boot_index && cpu.hardware_id != boot_id && index < capax_abi::MAX_CPUS {
            let result = psci_cpu_on(cpu.hardware_id, entry, index as u64);
            if result == 0 {
                expected += 1;
                expected_aps += 1;
            } else {
                crate::console::print(format_args!(
                    "capax: cpu {} start failed ret={}\n",
                    index, result
                ));
            }
        }
        index += 1;
    }
    // Wait for every successfully started AP to report itself online. A
    // broken trampoline fails the smoke timeout rather than racing markers.
    while crate::percpu::online_count() < expected {
        core::hint::spin_loop();
    }
    while crate::percpu::timer_ok_count() < expected_aps {
        core::hint::spin_loop();
    }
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

/// Parallel initrd loader/exec/exit stress path.
#[cfg(feature = "smp-exec-smoke")]
pub fn run_smp_exec_smoke() -> ! {
    user::run_smp_exec_smoke()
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

/// Cross-core notification wakeup smoke path.
#[cfg(feature = "smp-ipc-smoke")]
pub fn run_smp_ipc_smoke() {
    user::run_smp_ipc_smoke();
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

pub use super::arm_serial::{halt_forever, serial_putc};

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
