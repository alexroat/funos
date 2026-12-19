//! arm32 user-mode smoke path (M2.3, feature-gated).
//!
//! Mirrors the other bring-up slices: a private short-descriptor L1 table,
//! independent user code/stack mappings, exception vectors, entry into USR
//! mode, and the initial `svc #0` write/exit syscalls. It is not the final
//! process/scheduler model.

use core::arch::asm;

use capax_abi::{
    SYSCALL_ERROR, SYSCALL_EXIT, SYSCALL_WRITE, USER_CODE_32, USER_PAGE_SIZE, USER_SPACE_BASE_32,
    USER_SPACE_END_32, USER_STACK_TOP_32,
};

use super::mmu;

core::arch::global_asm!(include_str!("user.S"));
core::arch::global_asm!(include_str!("irq.S"));

const STACK_SIZE: usize = 16 * 1024;

#[repr(align(16))]
#[allow(dead_code)]
struct Stack([u8; STACK_SIZE]);

static mut KERNEL_SVC_STACK: Stack = Stack([0; STACK_SIZE]);

extern "C" {
    static arm32_vectors: u8;
    fn arm32_enter_user(root: u32, entry: u32, user_stack: u32, kernel_stack: u32);
    #[cfg(all(
        not(feature = "user-fault-smoke"),
        not(feature = "task-guard-smoke"),
        not(feature = "task-badptr-smoke"),
        not(feature = "task-timer-smoke"),
        not(feature = "task-tlb-smoke"),
        not(feature = "smp-ipc-smoke")
    ))]
    static capax_user_smoke_start: u8;
    #[cfg(all(
        not(feature = "user-fault-smoke"),
        not(feature = "task-guard-smoke"),
        not(feature = "task-badptr-smoke"),
        not(feature = "task-timer-smoke"),
        not(feature = "task-tlb-smoke"),
        not(feature = "smp-ipc-smoke")
    ))]
    static capax_user_smoke_end: u8;
    #[cfg(feature = "smp-ipc-smoke")]
    static capax_user_smp_ipc_start: u8;
    #[cfg(feature = "smp-ipc-smoke")]
    static capax_user_smp_ipc_end: u8;
    #[cfg(all(
        feature = "user-fault-smoke",
        not(feature = "task-guard-smoke"),
        not(feature = "task-badptr-smoke")
    ))]
    static capax_user_fault_start: u8;
    #[cfg(all(
        feature = "user-fault-smoke",
        not(feature = "task-guard-smoke"),
        not(feature = "task-badptr-smoke")
    ))]
    static capax_user_fault_end: u8;
    #[cfg(any(feature = "task-guard-smoke", feature = "task-multi-smoke"))]
    static capax_user_guard_start: u8;
    #[cfg(any(feature = "task-guard-smoke", feature = "task-multi-smoke"))]
    static capax_user_guard_end: u8;
    #[cfg(feature = "task-badptr-smoke")]
    static capax_user_badptr_start: u8;
    #[cfg(feature = "task-badptr-smoke")]
    static capax_user_badptr_end: u8;
    #[cfg(feature = "task-timer-smoke")]
    static capax_user_timer_start: u8;
    #[cfg(feature = "task-timer-smoke")]
    static capax_user_timer_end: u8;
    #[cfg(feature = "task-tlb-smoke")]
    static capax_user_tlb_start: u8;
    #[cfg(feature = "task-tlb-smoke")]
    static capax_user_tlb_end: u8;
}

fn kernel_stack_top() -> u32 {
    // SAFETY: private boot static; only its address is used.
    unsafe { core::ptr::addr_of_mut!(KERNEL_SVC_STACK) as usize as u32 + STACK_SIZE as u32 }
}

fn read_sctlr() -> u32 {
    let value: u32;
    // SAFETY: SCTLR is a privileged CP15 register.
    unsafe {
        asm!(
            "mrc p15, 0, {0}, c1, c0, 0",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

fn write_sctlr(value: u32) {
    // SAFETY: only SCTLR.V is changed by the caller while interrupts are off.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c1, c0, 0",
            in(reg) value,
            options(nostack, preserves_flags),
        );
    }
}

fn write_vbar(value: u32) {
    // SAFETY: VBAR_EL1 equivalent (CP15 VBAR) selects the exception vectors.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c12, c0, 0",
            in(reg) value,
            options(nostack, preserves_flags),
        );
    }
}

pub(crate) fn install_vectors() {
    // SAFETY: address of the 32-byte-aligned vector table; no reference is
    // created.
    let vectors = unsafe { core::ptr::addr_of!(arm32_vectors) } as usize as u32;
    if vectors & 0x1f != 0 {
        panic!("arm32: vector table is not 32-byte aligned");
    }
    // Use the normal vector base (VBAR) rather than the high-vector alias,
    // which overlaps the user window at 0xFFFF0000.
    write_sctlr(read_sctlr() & !(1 << 13));
    write_vbar(vectors);
    // SAFETY: architectural instruction-synchronization barrier.
    unsafe {
        asm!("isb", options(nostack));
    }
}

fn read_dfsr() -> u32 {
    let value: u32;
    // SAFETY: DFSR is a privileged CP15 register.
    unsafe {
        asm!(
            "mrc p15, 0, {0}, c5, c0, 0",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

fn read_dfar() -> u32 {
    let value: u32;
    // SAFETY: DFAR is a privileged CP15 register.
    unsafe {
        asm!(
            "mrc p15, 0, {0}, c6, c0, 0",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

fn syscall_write(frame: &mut [u32]) {
    let fd = frame[0];
    let pointer = frame[1] as u64;
    let length = frame[2];
    if fd != 1 || length > 512 {
        frame[0] = SYSCALL_ERROR as u32;
        return;
    }
    let mut buffer = [0u8; 512];
    let bytes = &mut buffer[..length as usize];
    if !mmu::copy_from_user_current(pointer, bytes) {
        frame[0] = SYSCALL_ERROR as u32;
        return;
    }
    crate::console::write_bytes(bytes);
    frame[0] = length;
}

fn syscall_dispatch(frame: &mut [u32], full_frame: *mut u32) {
    #[cfg(not(feature = "task-smoke"))]
    let _ = full_frame;
    match frame[7] {
        SYSCALL_WRITE => syscall_write(frame),
        SYSCALL_EXIT => {
            let code = frame[0];
            #[cfg(feature = "task-smoke")]
            {
                crate::console::print(format_args!("capax: task exit code={}\n", code));
                let next = crate::sched::terminate_current_with_status(0, code as u32);
                super::sched::sched_switch_to_frame(next);
            }
            #[cfg(not(feature = "task-smoke"))]
            {
                crate::console::print(format_args!("capax: user exit code={}\n", code));
                crate::arch::halt_forever();
            }
        }
        other => {
            #[cfg(feature = "task-smoke")]
            {
                let args = [
                    frame[0] as usize,
                    frame[1] as usize,
                    frame[2] as usize,
                    frame[3] as usize,
                    frame[4] as usize,
                    frame[5] as usize,
                ];
                if let Some(result) = crate::syscall::try_dispatch(other, args) {
                    if result == crate::syscall::SYSCALL_BLOCKED {
                        frame[0] = capax_abi::Error::WouldBlock.as_wire() as u32;
                        let next = crate::sched::block_current(full_frame as usize);
                        super::sched::sched_switch_to_frame(next);
                    }
                    frame[0] = result as u32;
                    return;
                }
            }
            let _ = other;
            frame[0] = SYSCALL_ERROR as u32;
        }
    }
}

/// Rust side of the SVC vector. The assembly handler saved r0-r12 and LR.
#[no_mangle]
pub extern "C" fn arm32_svc_dispatch(frame: *mut u32) {
    // SAFETY: the SVC handler passes a pointer to the full 80-byte scheduler
    // TrapFrame; the leading 14 words hold r0-r12 and LR_svc.
    let full_frame = frame;
    let frame = unsafe { core::slice::from_raw_parts_mut(frame, 14) };
    syscall_dispatch(frame, full_frame);
}

/// Rust side of the data-abort vector. The assembly handler switches from
/// Abort mode to SVC before calling so the kernel has a valid stack.
#[no_mangle]
pub extern "C" fn arm32_data_abort_dispatch(abort_lr: u32, abort_spsr: u32) -> ! {
    let dfsr = read_dfsr();
    let dfar = read_dfar();
    if abort_spsr & 0x1f == 0x10 {
        crate::console::print(format_args!(
            "capax: user exception dfsr={:#x} dfar={:#x} lr={:#x}\n",
            dfsr, dfar, abort_lr
        ));
        if dfar == USER_STACK_TOP_32 as u32 {
            crate::console::print(format_args!("capax: user guard-page fault\n"));
        }
        #[cfg(feature = "task-tlb-smoke")]
        if crate::tlb_test::fault_in_target(dfar as usize) {
            crate::console::print(format_args!("capax: tlb fault observed\n"));
        }
        if dfsr & 0xf == 0xf && dfsr & (1 << 11) != 0 {
            crate::console::print(format_args!("capax: user write-protection fault\n"));
        }
        crate::console::print(format_args!("capax: user fault handled\n"));
        #[cfg(feature = "task-smoke")]
        {
            crate::console::print(format_args!("capax: task fault terminated\n"));
            let next = crate::sched::terminate_current_with_status(0, 139);
            super::sched::sched_switch_to_frame(next);
        }
    } else {
        crate::console::print(format_args!(
            "capax: kernel exception dfsr={:#x} dfar={:#x} lr={:#x}\n",
            dfsr, dfar, abort_lr
        ));
    }
    crate::arch::halt_forever()
}

/// Rust side of the IRQ trap entry. Returns the frame to resume.
#[no_mangle]
pub extern "C" fn arm32_irq_dispatch(frame: *mut u32) -> *mut u32 {
    #[cfg(feature = "sched-smoke")]
    {
        return super::sched::timer_interrupt(frame as usize) as *mut u32;
    }
    #[cfg(not(feature = "sched-smoke"))]
    {
        let _ = frame;
        crate::console::print(format_args!("capax: unexpected IRQ\n"));
        crate::arch::halt_forever()
    }
}

/// Unhandled vectors (reset, undefined, prefetch abort, IRQ, FIQ, reserved).
#[no_mangle]
pub extern "C" fn arm32_unhandled_dispatch() -> ! {
    crate::console::print(format_args!("capax: unhandled exception\n"));
    crate::arch::halt_forever()
}

#[cfg(all(
    not(feature = "user-fault-smoke"),
    not(feature = "task-guard-smoke"),
    not(feature = "task-badptr-smoke"),
    not(feature = "task-timer-smoke"),
    not(feature = "task-tlb-smoke"),
    not(feature = "smp-ipc-smoke")
))]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled hello payload within .rodata.
    unsafe {
        (
            core::ptr::addr_of!(capax_user_smoke_start) as usize,
            core::ptr::addr_of!(capax_user_smoke_end) as usize,
        )
    }
}

#[cfg(feature = "smp-ipc-smoke")]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled notification-wait payload.
    unsafe {
        (
            core::ptr::addr_of!(capax_user_smp_ipc_start) as usize,
            core::ptr::addr_of!(capax_user_smp_ipc_end) as usize,
        )
    }
}

#[cfg(all(
    feature = "user-fault-smoke",
    not(feature = "task-guard-smoke"),
    not(feature = "task-badptr-smoke")
))]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled read-only code fault payload.
    unsafe {
        (
            core::ptr::addr_of!(capax_user_fault_start) as usize,
            core::ptr::addr_of!(capax_user_fault_end) as usize,
        )
    }
}

#[cfg(feature = "task-guard-smoke")]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled guard-page fault payload.
    unsafe {
        (
            core::ptr::addr_of!(capax_user_guard_start) as usize,
            core::ptr::addr_of!(capax_user_guard_end) as usize,
        )
    }
}

#[cfg(all(feature = "task-badptr-smoke", not(feature = "task-guard-smoke")))]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled invalid-pointer payload.
    unsafe {
        (
            core::ptr::addr_of!(capax_user_badptr_start) as usize,
            core::ptr::addr_of!(capax_user_badptr_end) as usize,
        )
    }
}

#[cfg(feature = "task-tlb-smoke")]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled infinite TLB-loop payload.
    unsafe {
        (
            core::ptr::addr_of!(capax_user_tlb_start) as usize,
            core::ptr::addr_of!(capax_user_tlb_end) as usize,
        )
    }
}

#[cfg(feature = "task-timer-smoke")]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled timer-loop payload.
    unsafe {
        (
            core::ptr::addr_of!(capax_user_timer_start) as usize,
            core::ptr::addr_of!(capax_user_timer_end) as usize,
        )
    }
}

fn build_user_address_space_from(start: usize, end: usize) -> Option<mmu::UserAddressSpace> {
    let mut aspace = mmu::UserAddressSpace::new()?;
    if !build_user_image_from(&mut aspace, start, end) {
        return None;
    }
    Some(aspace)
}

fn build_user_address_space() -> Option<mmu::UserAddressSpace> {
    let (start, end) = payload_bounds();
    build_user_address_space_from(start, end)
}

fn build_user_image_from(aspace: &mut mmu::UserAddressSpace, start: usize, end: usize) -> bool {
    if end <= start || end - start > USER_PAGE_SIZE as usize {
        return false;
    }
    let length = end - start;
    let code_frame = match crate::memory::alloc_zeroed_page() {
        Some(frame) => frame,
        None => return false,
    };
    let stack_frame = match crate::memory::alloc_zeroed_page() {
        Some(frame) => frame,
        None => return false,
    };
    // SAFETY: both frames are freshly allocated, zeroed, and identity mapped
    // while the kernel root is active. Source and destination do not overlap.
    unsafe {
        core::ptr::copy_nonoverlapping(start as *const u8, code_frame as usize as *mut u8, length);
    }
    if !aspace.map_page(USER_CODE_32, code_frame, false, true) {
        return false;
    }
    if !aspace.map_page(USER_STACK_TOP_32 - USER_PAGE_SIZE, stack_frame, true, false) {
        return false;
    }
    if aspace.page_present(USER_SPACE_BASE_32)
        || aspace.page_present(USER_SPACE_END_32 - USER_PAGE_SIZE)
    {
        return false;
    }
    true
}

/// Create the user address space and enter USR mode. Halt if the test returns.
pub fn run() {
    let aspace = match build_user_address_space() {
        Some(aspace) => aspace,
        None => panic!("arm32: failed to create user address space"),
    };
    install_vectors();
    crate::console::print(format_args!("capax: user guards=ok\n"));
    crate::console::print(format_args!("capax: entering user mode\n"));
    // SAFETY: the user L1 table, vectors, and kernel stack are ready; kernel
    // mappings remain supervisor-only in the user root.
    unsafe {
        arm32_enter_user(
            aspace.root(),
            USER_CODE_32 as u32,
            USER_STACK_TOP_32 as u32,
            kernel_stack_top(),
        );
    }
    crate::arch::halt_forever()
}

/// M2.5 feature-gated user-task termination smoke for arm32.

#[cfg(feature = "task-stress-smoke")]
pub fn run_task_stress_smoke() {
    let guard_start = unsafe { core::ptr::addr_of!(capax_user_guard_start) as usize };
    let guard_end = unsafe { core::ptr::addr_of!(capax_user_guard_end) as usize };
    let hello_start = unsafe { core::ptr::addr_of!(capax_user_smoke_start) as usize };
    let hello_end = unsafe { core::ptr::addr_of!(capax_user_smoke_end) as usize };
    crate::arch::sched_prepare();
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("failed to create stress idle thread");
    }
    for index in 0..8usize {
        let (start, end) = if index % 2 == 0 {
            (guard_start, guard_end)
        } else {
            (hello_start, hello_end)
        };
        let aspace = build_user_address_space_from(start, end)
            .expect("failed to build stress task address space");
        if crate::sched::create_user_thread(
            1,
            aspace.root() as usize,
            USER_CODE_32,
            USER_STACK_TOP_32,
        )
        .is_none()
        {
            panic!("failed to create stress user task");
        }
    }
    crate::console::print(format_args!("capax: stress starting\n"));
    crate::sched::start()
}

#[cfg(feature = "task-tlb-smoke")]
pub fn run_task_tlb_smoke() {
    let aspace = build_user_address_space().expect("failed to build tlb task image");
    crate::arch::sched_prepare();
    crate::tlb_test::arm(
        aspace.root() as usize,
        (USER_STACK_TOP_32 - USER_PAGE_SIZE) as usize,
    );
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("failed to create task idle thread");
    }
    if crate::sched::create_user_thread(1, aspace.root() as usize, USER_CODE_32, USER_STACK_TOP_32)
        .is_none()
    {
        panic!("failed to create tlb user task");
    }
    crate::console::print(format_args!("capax: task tlb starting\n"));
    crate::sched::start()
}

#[cfg(feature = "task-timer-smoke")]
pub fn run_task_timer_smoke() {
    let aspace = build_user_address_space().expect("failed to build timer task image");
    crate::arch::sched_prepare();
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("failed to create task idle thread");
    }
    if crate::sched::create_user_thread(1, aspace.root() as usize, USER_CODE_32, USER_STACK_TOP_32)
        .is_none()
    {
        panic!("failed to create timer user task");
    }
    if crate::sched::create_timer_worker_thread().is_none() {
        panic!("failed to create timer worker thread");
    }
    crate::console::print(format_args!("capax: task timer starting\n"));
    crate::sched::start()
}

#[cfg(feature = "task-multi-smoke")]
pub fn run_task_multi_smoke() {
    let guard_aspace = unsafe {
        build_user_address_space_from(
            core::ptr::addr_of!(capax_user_guard_start) as usize,
            core::ptr::addr_of!(capax_user_guard_end) as usize,
        )
    }
    .expect("failed to build guard task address space");
    let hello_aspace = unsafe {
        build_user_address_space_from(
            core::ptr::addr_of!(capax_user_smoke_start) as usize,
            core::ptr::addr_of!(capax_user_smoke_end) as usize,
        )
    }
    .expect("failed to build hello task address space");
    crate::arch::sched_prepare();
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("failed to create task idle thread");
    }
    if crate::sched::create_user_thread(
        1,
        guard_aspace.root() as usize,
        USER_CODE_32,
        USER_STACK_TOP_32,
    )
    .is_none()
    {
        panic!("failed to create guard task");
    }
    if crate::sched::create_user_thread(
        1,
        hello_aspace.root() as usize,
        USER_CODE_32,
        USER_STACK_TOP_32,
    )
    .is_none()
    {
        panic!("failed to create hello task");
    }
    crate::console::print(format_args!("capax: task multi starting\n"));
    crate::sched::start()
}

#[cfg(feature = "smp-user-smoke")]
pub fn run_smp_user_smoke() {
    crate::arch::sched_prepare();
    for cpu in 0..capax_abi::MAX_CPUS {
        if !crate::percpu::is_online(cpu) {
            continue;
        }
        let aspace = build_user_address_space().expect("failed to build smp user image");
        let process = crate::process::create_process().expect("failed to create smp user process");
        if crate::sched::create_user_thread_for_process_on(
            cpu,
            1,
            process,
            aspace.root() as usize,
            USER_CODE_32 as u64,
            USER_STACK_TOP_32 as u64,
        )
        .is_none()
        {
            panic!("failed to create smp user thread");
        }
    }
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("failed to create smp user idle thread");
    }
    crate::console::print(format_args!("capax: smp user starting\n"));
    crate::sched::start()
}

#[cfg(feature = "smp-ipc-smoke")]
pub fn run_smp_ipc_smoke() {
    let aspace = build_user_address_space().expect("failed to build smp ipc image");
    crate::arch::sched_prepare();
    if !crate::percpu::is_online(1) {
        panic!("smp ipc: CPU1 is offline");
    }
    let user = crate::sched::create_user_thread(
        1,
        aspace.root() as usize,
        USER_CODE_32 as u64,
        USER_STACK_TOP_32 as u64,
    )
    .expect("failed to create smp ipc user thread");
    if crate::sched::create_thread_on(
        1,
        capax_kernel_core::sched::ThreadKind::Kernel,
        1,
        crate::sched::smp_ipc_worker as usize,
        user.raw() as usize,
    )
    .is_none()
    {
        panic!("failed to create smp ipc worker");
    }
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("failed to create smp ipc idle thread");
    }
    crate::console::print(format_args!("capax: smp ipc starting\n"));
    crate::sched::start()
}

#[cfg(feature = "task-smoke")]
pub fn run_task_smoke() {
    let aspace = build_user_address_space().expect("arm32: failed to build user task image");
    crate::arch::sched_prepare();
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("arm32: failed to create task idle thread");
    }
    if crate::sched::create_user_thread(
        1,
        aspace.root() as usize,
        USER_CODE_32 as u64,
        USER_STACK_TOP_32 as u64,
    )
    .is_none()
    {
        panic!("arm32: failed to create user task");
    }
    crate::console::print(format_args!("capax: task starting\n"));
    crate::sched::start()
}

#[cfg(feature = "task-smoke")]
pub fn vm_teardown_self_test() -> bool {
    let before = crate::memory::free_frame_count();
    let mut aspace = match mmu::UserAddressSpace::new() {
        Some(aspace) => aspace,
        None => return false,
    };
    let frame = match crate::memory::alloc_zeroed_page() {
        Some(frame) => frame,
        None => return false,
    };
    if !aspace.map_page(USER_CODE_32, frame, false, true) {
        return false;
    }
    let root = aspace.root() as usize;
    mmu::destroy_user_address_space(root);
    crate::memory::free_frame_count() == before
}
