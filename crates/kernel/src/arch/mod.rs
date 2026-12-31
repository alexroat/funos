//! Architecture dispatch. Each target compiles exactly one entry module.

#[cfg(target_arch = "x86")]
mod x86_32;
#[cfg(target_arch = "x86_64")]
mod x86_64;
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
mod x86_serial;

#[cfg(target_arch = "arm")]
mod arm32;
#[cfg(target_arch = "aarch64")]
mod arm64;
#[cfg(any(target_arch = "arm", target_arch = "aarch64"))]
mod arm_serial;

#[cfg(all(feature = "task-smoke", target_arch = "arm"))]
pub(crate) use arm32::mmu::destroy_user_address_space;
#[cfg(all(feature = "smp-sched-smoke", target_arch = "arm"))]
pub(crate) use arm32::mmu::tlb_current_root;
#[cfg(all(feature = "sched-smoke", target_arch = "arm"))]
pub(crate) use arm32::mmu::tlb_shootdown;
#[cfg(all(feature = "task-tlb-smoke", target_arch = "arm"))]
pub(crate) use arm32::mmu::unmap_user_page;
#[cfg(all(feature = "task-smoke", target_arch = "arm"))]
pub(crate) use arm32::mmu::{
    copy_from_user_current, copy_to_user_current, validate_user_write_current,
};
#[cfg(all(feature = "sched-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_sched_smoke;
#[cfg(all(feature = "smp-ipc-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_smp_ipc_smoke;
#[cfg(all(feature = "smp-irq-tlb-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_smp_irq_tlb_smoke;
#[cfg(all(feature = "smp-sched-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_smp_sched_smoke;
#[cfg(all(feature = "smp-tlb-multi-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_smp_tlb_multi_smoke;
#[cfg(all(feature = "smp-user-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_smp_user_smoke;
#[cfg(all(feature = "task-multi-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_task_multi_smoke;
#[cfg(all(feature = "task-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_task_smoke;
#[cfg(all(feature = "task-stress-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_task_stress_smoke;
#[cfg(all(feature = "task-timer-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_task_timer_smoke;
#[cfg(all(feature = "task-tlb-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_task_tlb_smoke;
#[cfg(all(feature = "user-smoke", target_arch = "arm"))]
#[allow(unused_imports)]
pub use arm32::run_user_smoke;
#[cfg(all(feature = "task-smoke", target_arch = "arm"))]
pub use arm32::sched::{sched_activate, sched_build_user_context};
#[cfg(all(feature = "sched-smoke", target_arch = "arm"))]
pub use arm32::sched::{
    sched_build_context, sched_prepare, sched_start_context, sched_wait_for_interrupt,
};
#[cfg(all(feature = "sched-smoke", target_arch = "arm"))]
pub use arm32::send_reschedule_ipi;
#[cfg(all(feature = "task-smoke", target_arch = "arm"))]
pub use arm32::serial_try_read_byte;
#[cfg(target_arch = "arm")]
pub use arm32::start_secondary_cpus;
#[cfg(all(feature = "task-smoke", target_arch = "arm"))]
pub use arm32::vm_teardown_self_test;
#[cfg(target_arch = "arm")]
pub use arm32::{
    cpu_hardware_id, halt_forever, interrupts_disable, interrupts_restore, protect_kernel_memory,
    serial_putc,
};
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub use arm64::load_user_image;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub use arm64::sched::sched_set_tls;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub use arm64::sched::{upcall_install, upcall_restore, upcall_save};
#[cfg(all(feature = "task-smoke", not(target_arch = "aarch64")))]
pub fn sched_set_tls(_tls: usize) {}
#[cfg(all(feature = "task-smoke", not(target_arch = "aarch64")))]
pub fn upcall_save(_context: usize, _out: &mut [u8]) -> bool {
    false
}
#[cfg(all(feature = "task-smoke", not(target_arch = "aarch64")))]
pub fn upcall_install(_context: usize, _entry: u64, _link: u64, _bits: u64) -> bool {
    false
}
#[cfg(all(feature = "task-smoke", not(target_arch = "aarch64")))]
pub fn upcall_restore(_context: usize, _saved: &[u8]) -> bool {
    false
}
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::destroy_user_address_space;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::map_user_anon_pages_current;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::map_user_buffer_pages_current;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::map_user_device_pages_current;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::map_user_shared_pages_current;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::protect_user_anon_pages_current;
#[cfg(all(feature = "smp-sched-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::tlb_current_root;
#[cfg(all(feature = "sched-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::tlb_shootdown;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::unmap_user_anon_pages_current;
#[cfg(all(feature = "task-tlb-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::unmap_user_page;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::mmu::{
    copy_from_user_current, copy_to_user_current, validate_user_write_current,
};
#[cfg(all(feature = "init-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_init_smoke;
#[cfg(all(feature = "sched-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_sched_smoke;
#[cfg(all(feature = "smp-exec-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_smp_exec_smoke;
#[cfg(all(feature = "smp-ipc-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_smp_ipc_smoke;
#[cfg(all(feature = "smp-irq-tlb-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_smp_irq_tlb_smoke;
#[cfg(all(feature = "smp-sched-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_smp_sched_smoke;
#[cfg(all(feature = "smp-tlb-multi-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_smp_tlb_multi_smoke;
#[cfg(all(feature = "smp-user-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_smp_user_smoke;
#[cfg(all(feature = "task-multi-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_task_multi_smoke;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_task_smoke;
#[cfg(all(feature = "task-stress-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_task_stress_smoke;
#[cfg(all(feature = "task-timer-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_task_timer_smoke;
#[cfg(all(feature = "task-tlb-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_task_tlb_smoke;
#[cfg(all(feature = "user-smoke", target_arch = "aarch64"))]
#[allow(unused_imports)]
pub use arm64::run_user_smoke;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub use arm64::sched::sched_activate;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub use arm64::sched::sched_build_cloned_user_context;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub use arm64::sched::sched_build_user_context;
#[cfg(all(feature = "sched-smoke", target_arch = "aarch64"))]
pub use arm64::sched::{
    sched_build_context, sched_prepare, sched_start_context, sched_wait_for_interrupt,
};
#[cfg(all(feature = "sched-smoke", target_arch = "aarch64"))]
pub use arm64::send_reschedule_ipi;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub use arm64::serial_try_read_byte;
#[cfg(target_arch = "aarch64")]
pub use arm64::start_secondary_cpus;
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub(crate) use arm64::timer::{
    clear_device_spi_pending, device_spi_enabled, device_spi_target, disable_device_spi,
    enable_device_spi, init_cpu_interface, init_distributor,
};
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub use arm64::vm_teardown_self_test;
#[cfg(target_arch = "aarch64")]
pub use arm64::{
    cpu_hardware_id, halt_forever, interrupts_disable, interrupts_restore, protect_kernel_memory,
    serial_putc,
};
#[cfg(all(feature = "task-smoke", target_arch = "x86"))]
pub(crate) use x86_32::mmu::destroy_user_address_space;
#[cfg(all(feature = "smp-sched-smoke", target_arch = "x86"))]
pub(crate) use x86_32::mmu::tlb_current_root;
#[cfg(all(feature = "sched-smoke", target_arch = "x86"))]
pub(crate) use x86_32::mmu::tlb_shootdown;
#[cfg(all(feature = "task-tlb-smoke", target_arch = "x86"))]
pub(crate) use x86_32::mmu::unmap_user_page;
#[cfg(all(feature = "task-smoke", target_arch = "x86"))]
pub(crate) use x86_32::mmu::{
    copy_from_user_current, copy_to_user_current, validate_user_write_current,
};
#[cfg(all(feature = "sched-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_sched_smoke;
#[cfg(all(feature = "smp-ipc-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_smp_ipc_smoke;
#[cfg(all(feature = "smp-irq-tlb-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_smp_irq_tlb_smoke;
#[cfg(all(feature = "smp-sched-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_smp_sched_smoke;
#[cfg(all(feature = "smp-tlb-multi-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_smp_tlb_multi_smoke;
#[cfg(all(feature = "smp-user-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_smp_user_smoke;
#[cfg(all(feature = "task-multi-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_task_multi_smoke;
#[cfg(all(feature = "task-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_task_smoke;
#[cfg(all(feature = "task-stress-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_task_stress_smoke;
#[cfg(all(feature = "task-timer-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_task_timer_smoke;
#[cfg(all(feature = "task-tlb-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_task_tlb_smoke;
#[cfg(all(feature = "user-smoke", target_arch = "x86"))]
#[allow(unused_imports)]
pub use x86_32::run_user_smoke;
#[cfg(all(feature = "task-smoke", target_arch = "x86"))]
pub use x86_32::sched::{sched_activate, sched_build_user_context};
#[cfg(all(feature = "sched-smoke", target_arch = "x86"))]
pub use x86_32::sched::{
    sched_build_context, sched_prepare, sched_start_context, sched_wait_for_interrupt,
};
#[cfg(all(feature = "sched-smoke", target_arch = "x86"))]
pub use x86_32::send_reschedule_ipi;
#[cfg(all(feature = "task-smoke", target_arch = "x86"))]
pub use x86_32::serial_try_read_byte;
#[cfg(target_arch = "x86")]
pub use x86_32::start_secondary_cpus;
#[cfg(all(feature = "task-smoke", target_arch = "x86"))]
pub use x86_32::vm_teardown_self_test;
#[cfg(target_arch = "x86")]
pub use x86_32::{
    cpu_hardware_id, halt_forever, interrupts_disable, interrupts_restore, protect_kernel_memory,
    serial_putc,
};
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub use x86_64::load_user_image;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::destroy_user_address_space;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::map_user_anon_pages_current;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::map_user_buffer_pages_current;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::map_user_device_pages_current;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::map_user_shared_pages_current;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::protect_user_anon_pages_current;
#[cfg(all(feature = "smp-sched-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::tlb_current_root;
#[cfg(all(feature = "sched-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::tlb_shootdown;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::unmap_user_anon_pages_current;
#[cfg(all(feature = "task-tlb-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::unmap_user_page;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::mmu::{
    copy_from_user_current, copy_to_user_current, validate_user_write_current,
};
#[cfg(all(feature = "init-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_init_smoke;
#[cfg(all(feature = "sched-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_sched_smoke;
#[cfg(all(feature = "smp-ipc-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_smp_ipc_smoke;
#[cfg(all(feature = "smp-irq-tlb-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_smp_irq_tlb_smoke;
#[cfg(all(feature = "smp-sched-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_smp_sched_smoke;
#[cfg(all(feature = "smp-tlb-multi-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_smp_tlb_multi_smoke;
#[cfg(all(feature = "smp-user-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_smp_user_smoke;
#[cfg(all(feature = "task-multi-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_task_multi_smoke;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_task_smoke;
#[cfg(all(feature = "task-stress-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_task_stress_smoke;
#[cfg(all(feature = "task-timer-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_task_timer_smoke;
#[cfg(all(feature = "task-tlb-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_task_tlb_smoke;
#[cfg(all(feature = "user-smoke", target_arch = "x86_64"))]
#[allow(unused_imports)]
pub use x86_64::run_user_smoke;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub(crate) use x86_64::sched::{pic_mask_irq, pic_unmask_irq};
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub use x86_64::sched::{sched_activate, sched_build_user_context};
#[cfg(all(feature = "sched-smoke", target_arch = "x86_64"))]
pub use x86_64::sched::{
    sched_build_context, sched_prepare, sched_start_context, sched_wait_for_interrupt,
};
#[cfg(all(feature = "sched-smoke", target_arch = "x86_64"))]
pub use x86_64::send_reschedule_ipi;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub use x86_64::serial_try_read_byte;
#[cfg(target_arch = "x86_64")]
pub use x86_64::start_secondary_cpus;
#[cfg(all(feature = "task-smoke", target_arch = "x86_64"))]
pub use x86_64::vm_teardown_self_test;
#[cfg(target_arch = "x86_64")]
pub use x86_64::{
    cpu_hardware_id, halt_forever, interrupts_disable, interrupts_restore, protect_kernel_memory,
    serial_putc,
};

#[cfg(all(
    feature = "task-smoke",
    not(any(target_arch = "aarch64", target_arch = "x86_64"))
))]
pub fn load_user_image(_bytes: &[u8]) -> Option<(usize, u64)> {
    None
}

#[cfg(all(
    feature = "task-smoke",
    not(any(target_arch = "aarch64", target_arch = "x86_64"))
))]
pub(crate) fn map_user_shared_pages_current(_frames: &[u64], _writable: bool) -> bool {
    false
}

#[cfg(all(
    feature = "task-smoke",
    not(any(target_arch = "aarch64", target_arch = "x86_64"))
))]
pub(crate) fn map_user_anon_pages_current(_frames: &[u64], _base: u64, _writable: bool) -> bool {
    false
}

#[cfg(all(
    feature = "task-smoke",
    not(any(target_arch = "aarch64", target_arch = "x86_64"))
))]
pub(crate) fn unmap_user_anon_pages_current(_base: u64, _pages: usize) -> bool {
    false
}

#[cfg(all(
    feature = "task-smoke",
    not(any(target_arch = "aarch64", target_arch = "x86_64"))
))]
pub(crate) fn protect_user_anon_pages_current(_base: u64, _pages: usize, _writable: bool) -> bool {
    false
}

/// Monotonic high-resolution counter for measurement. This is a generic
/// mechanism; POSIX timer policy stays in user space.
#[allow(dead_code)]
#[cfg(target_arch = "aarch64")]
pub fn counter() -> u64 {
    let value: u64;
    // SAFETY: CNTVCT_EL0 is an EL1-readable virtual timer counter.
    unsafe {
        core::arch::asm!(
            "mrs {0}, cntvct_el0",
            out(reg) value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

#[allow(dead_code)]
#[cfg(target_arch = "aarch64")]
pub fn counter_freq() -> u64 {
    let value: u64;
    // SAFETY: CNTFRQ_EL0 is an EL1-readable timer frequency register.
    unsafe {
        core::arch::asm!(
            "mrs {0}, cntfrq_el0",
            out(reg) value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

#[allow(dead_code)]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub fn counter() -> u64 {
    let low: u32;
    let high: u32;
    // SAFETY: RDTSC is available on every x86 target supported here.
    unsafe {
        core::arch::asm!(
            "rdtsc",
            out("eax") low,
            out("edx") high,
            options(nomem, nostack, preserves_flags)
        );
    }
    ((high as u64) << 32) | low as u64
}

#[allow(dead_code)]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub fn counter_freq() -> u64 {
    // TSC frequency is not calibrated by the kernel yet.
    0
}

#[allow(dead_code)]
#[cfg(target_arch = "arm")]
pub fn counter() -> u64 {
    crate::percpu::monotonic_ticks() as u64
}

#[allow(dead_code)]
#[cfg(target_arch = "arm")]
pub fn counter_freq() -> u64 {
    100
}
