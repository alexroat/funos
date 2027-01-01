//! arm64 user-mode smoke path (M2.3, feature-gated).
//!
//! Builds one private TTBR0 address space, maps an embedded test payload and
//! guarded stack, installs exception vectors, enters EL0, and handles the
//! initial `svc #0` write/exit syscalls. It is a bring-up path for the M2
//! security boundary, not the final process/scheduler model.

use core::arch::asm;

#[cfg(feature = "task-smoke")]
use capax_abi::Error;
#[allow(unused_imports)]
use capax_abi::{
    SYSCALL_ERROR, SYSCALL_EXEC, SYSCALL_EXEC_IMAGE, SYSCALL_EXIT, SYSCALL_FORK,
    SYSCALL_THREAD_EXIT, SYSCALL_UPCALL_RETURN, SYSCALL_WRITE, USER_CODE_64, USER_PAGE_SIZE,
    USER_SPACE_BASE_64, USER_SPACE_END_64, USER_STACK_PAGES_64, USER_STACK_TOP_64,
};
#[cfg(feature = "task-smoke")]
use capax_kernel_core::elf::{parse_elf64, ElfImage, PF_W, PF_X};

use super::mmu;

core::arch::global_asm!(include_str!("user.S"));

const STACK_SIZE: usize = 16 * 1024;

#[repr(align(16))]
#[allow(dead_code)]
struct Stack([u8; STACK_SIZE]);

static mut KERNEL_EL1_STACK: Stack = Stack([0; STACK_SIZE]);

extern "C" {
    static arm64_vectors: u8;
    fn arm64_enter_user(root: u64, entry: u64, user_stack: u64, kernel_stack: u64);
    #[cfg(all(
        not(feature = "user-fault-smoke"),
        not(feature = "task-guard-smoke"),
        not(feature = "task-badptr-smoke"),
        not(feature = "task-timer-smoke"),
        not(feature = "task-tlb-smoke"),
        not(feature = "task-ipc-smoke"),
        not(feature = "smp-ipc-smoke")
    ))]
    static capax_user_smoke_start: u8;
    #[cfg(all(
        not(feature = "user-fault-smoke"),
        not(feature = "task-guard-smoke"),
        not(feature = "task-badptr-smoke"),
        not(feature = "task-timer-smoke"),
        not(feature = "task-ipc-smoke"),
        not(feature = "smp-ipc-smoke")
    ))]
    static capax_user_smoke_end: u8;
    #[cfg(feature = "task-ipc-smoke")]
    static capax_user_ipc_start: u8;
    #[cfg(feature = "task-ipc-smoke")]
    static capax_user_ipc_end: u8;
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

fn kernel_stack_top() -> u64 {
    // SAFETY: private boot static; only its address is used.
    unsafe { core::ptr::addr_of_mut!(KERNEL_EL1_STACK) as usize as u64 + STACK_SIZE as u64 }
}

fn read_esr() -> u64 {
    let value: u64;
    // SAFETY: ESR_EL1 is an EL1 exception-syndrome register.
    unsafe {
        asm!(
            "mrs {0}, esr_el1",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

fn read_far() -> u64 {
    let value: u64;
    // SAFETY: FAR_EL1 is an EL1 fault-address register.
    unsafe {
        asm!(
            "mrs {0}, far_el1",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

fn read_elr() -> u64 {
    let value: u64;
    // SAFETY: ELR_EL1 is an EL1 exception-link register.
    unsafe {
        asm!(
            "mrs {0}, elr_el1",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

fn syscall_write(frame: &mut [u64]) {
    let fd = frame[0];
    let pointer = frame[1];
    let length = frame[2];
    if fd != 1 || length > 512 {
        frame[0] = SYSCALL_ERROR;
        return;
    }
    let mut buffer = [0u8; 512];
    let bytes = &mut buffer[..length as usize];
    if !mmu::copy_from_user_current(pointer, bytes) {
        frame[0] = SYSCALL_ERROR;
        return;
    }
    crate::console::write_bytes(bytes);
    frame[0] = length;
}

fn report_user_exception(esr: u64, far: u64, elr: u64, write_protection: bool) {
    crate::console::print(format_args!(
        "capax: user exception esr={:#x} far={:#x} elr={:#x}\n",
        esr, far, elr
    ));
    if far == USER_STACK_TOP_64 {
        crate::console::print(format_args!("capax: user guard-page fault\n"));
    }
    #[cfg(feature = "task-tlb-smoke")]
    if crate::tlb_test::fault_in_target(far as usize) {
        crate::console::print(format_args!("capax: tlb fault observed\n"));
    }
    if write_protection {
        crate::console::print(format_args!("capax: user write-protection fault\n"));
    }
    crate::console::print(format_args!("capax: user fault handled\n"));
}

/// Replace the current image with a named initrd image while keeping the
/// process, capability table, thread, and kernel stack. The new address space
/// becomes active before the old private tree is released.
#[cfg(feature = "task-smoke")]
fn arm64_exec(frame_slice: &mut [u64], frame: *mut u64) -> *mut u64 {
    let length = frame_slice[1] as usize;
    // Third exec argument: optional argv endpoint handle. 0 means the image
    // uses the fifth bootstrap cap (or no argv); non-zero is delivered in x0
    // to the new image's entry. The capability stays in the process table.
    let argv_handle = frame_slice[2];
    if length == 0 || length > 16 {
        frame_slice[0] = Error::InvalidArgument.as_wire() as u64;
        return frame;
    }
    let mut name = [0u8; 16];
    if !crate::arch::copy_from_user_current(frame_slice[0], &mut name[..length]) {
        frame_slice[0] = Error::InvalidAddress.as_wire() as u64;
        return frame;
    }
    let (root, entry) = match crate::process::load_named_image(&name[..length]) {
        Ok(image) => image,
        Err(error) => {
            frame_slice[0] = error.as_wire() as u64;
            return frame;
        }
    };
    let old_root = match crate::sched::current_address_space() {
        Some(root) => root,
        None => {
            crate::arch::destroy_user_address_space(root);
            frame_slice[0] = Error::Internal.as_wire() as u64;
            return frame;
        }
    };
    if !crate::sched::set_current_address_space(root) {
        crate::arch::destroy_user_address_space(root);
        frame_slice[0] = Error::Internal.as_wire() as u64;
        return frame;
    }
    if !super::sched::sched_reset_user_context(
        frame as usize,
        entry,
        USER_STACK_TOP_64,
        argv_handle,
    ) {
        let _ = crate::sched::set_current_address_space(old_root);
        crate::arch::destroy_user_address_space(root);
        frame_slice[0] = Error::Internal.as_wire() as u64;
        return frame;
    }
    super::mmu::switch_root(root as u64);
    if let Some(process) = crate::sched::current_process() {
        crate::process::detach_mapped_buffers(process);
        crate::process::reset_anonymous_pages(process);
        crate::upcall::reset(process);
    }
    if old_root != 0 {
        crate::arch::destroy_user_address_space(old_root);
    }
    frame
}

/// Maximum ELF image accepted by SYSCALL_EXEC_IMAGE. The buffer lives in BSS
/// (not in the kernel file) and is guarded by a single atomic busy flag; a
/// concurrent exec receives Error::Busy instead of racing the copy/load.
#[cfg(feature = "task-smoke")]
const EXEC_IMAGE_LIMIT: usize = 128 * 1024;
#[cfg(feature = "task-smoke")]
static EXEC_IMAGE_BUSY: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
#[cfg(feature = "task-smoke")]
static mut EXEC_IMAGE_BUFFER: [u8; EXEC_IMAGE_LIMIT] = [0; EXEC_IMAGE_LIMIT];

/// Replace the current image with an ELF image supplied by the caller's user
/// memory. Capability access is preserved exactly as for SYSCALL_EXEC; the
/// optional argv endpoint is delivered in x0 to the new image.
#[cfg(feature = "task-smoke")]
fn arm64_exec_image(frame_slice: &mut [u64], frame: *mut u64) -> *mut u64 {
    let pointer = frame_slice[0];
    let length = frame_slice[1] as usize;
    let argv_handle = frame_slice[2];
    if length == 0 || length > EXEC_IMAGE_LIMIT {
        frame_slice[0] = Error::InvalidArgument.as_wire() as u64;
        return frame;
    }
    if EXEC_IMAGE_BUSY
        .compare_exchange(
            false,
            true,
            core::sync::atomic::Ordering::AcqRel,
            core::sync::atomic::Ordering::Acquire,
        )
        .is_err()
    {
        frame_slice[0] = Error::Busy.as_wire() as u64;
        return frame;
    }
    // SAFETY: the busy flag gives one writer; load_user_image copies the
    // bytes into fresh pages before the flag is released.
    let loaded = unsafe {
        let buffer = core::slice::from_raw_parts_mut(
            core::ptr::addr_of_mut!(EXEC_IMAGE_BUFFER) as *mut u8,
            length,
        );
        if crate::arch::copy_from_user_current(pointer, buffer) {
            load_user_image(buffer)
                .map(Ok)
                .unwrap_or(Err(Error::InvalidArgument))
        } else {
            Err(Error::InvalidAddress)
        }
    };
    EXEC_IMAGE_BUSY.store(false, core::sync::atomic::Ordering::Release);
    let (root, entry) = match loaded {
        Ok(image) => image,
        Err(error) => {
            frame_slice[0] = error.as_wire() as u64;
            return frame;
        }
    };
    let old_root = match crate::sched::current_address_space() {
        Some(root) => root,
        None => {
            crate::arch::destroy_user_address_space(root);
            frame_slice[0] = Error::Internal.as_wire() as u64;
            return frame;
        }
    };
    if !crate::sched::set_current_address_space(root) {
        crate::arch::destroy_user_address_space(root);
        frame_slice[0] = Error::Internal.as_wire() as u64;
        return frame;
    }
    if !super::sched::sched_reset_user_context(
        frame as usize,
        entry,
        USER_STACK_TOP_64,
        argv_handle,
    ) {
        let _ = crate::sched::set_current_address_space(old_root);
        crate::arch::destroy_user_address_space(root);
        frame_slice[0] = Error::Internal.as_wire() as u64;
        return frame;
    }
    super::mmu::switch_root(root as u64);
    if let Some(process) = crate::sched::current_process() {
        crate::process::detach_mapped_buffers(process);
        crate::process::reset_anonymous_pages(process);
        crate::upcall::reset(process);
    }
    if old_root != 0 {
        crate::arch::destroy_user_address_space(old_root);
    }
    frame
}

/// Rust side of the lower-EL AArch64 synchronous exception vector. The
/// assembly saves a full trap frame and resumes the frame pointer returned.
#[cfg(feature = "task-smoke")]
fn arm64_fork(frame: *mut u64) -> *mut u64 {
    // SAFETY: the vector passes the full 816-byte saved frame; the first 31
    // words are x0..x30 and the frame stays valid for the kernel copy.
    let frame_slice = unsafe { core::slice::from_raw_parts_mut(frame, 31) };
    let parent = match crate::sched::current_process() {
        Some(parent) => parent,
        None => {
            frame_slice[0] = Error::Internal.as_wire() as u64;
            return frame;
        }
    };
    let address_space = match super::mmu::clone_current_user_address_space() {
        Some(root) => root,
        None => {
            frame_slice[0] = Error::OutOfMemory.as_wire() as u64;
            return frame;
        }
    };
    match crate::process::fork_child(parent, address_space, frame as usize) {
        Ok(handle) => {
            frame_slice[0] = handle.raw() as u64;
            frame
        }
        Err(error) => {
            frame_slice[0] = error.as_wire() as u64;
            frame
        }
    }
}

#[no_mangle]
pub extern "C" fn arm64_sync_dispatch(frame: *mut u64) -> *mut u64 {
    // SAFETY: the assembly vector passes a pointer to the saved x0-x30 frame;
    // the frame is valid for this callback.
    let frame_slice = unsafe { core::slice::from_raw_parts_mut(frame, 31) };
    let esr = read_esr();
    let ec = (esr >> 26) & 0x3f;
    match ec {
        0x15 => match frame_slice[8] as u32 {
            SYSCALL_WRITE => {
                syscall_write(frame_slice);
                frame
            }
            SYSCALL_EXEC => {
                #[cfg(feature = "task-smoke")]
                {
                    return arm64_exec(frame_slice, frame);
                }
                #[cfg(not(feature = "task-smoke"))]
                {
                    frame_slice[0] = SYSCALL_ERROR;
                    frame
                }
            }
            SYSCALL_EXEC_IMAGE => {
                #[cfg(feature = "task-smoke")]
                {
                    return arm64_exec_image(frame_slice, frame);
                }
                #[cfg(not(feature = "task-smoke"))]
                {
                    frame_slice[0] = SYSCALL_ERROR;
                    frame
                }
            }
            SYSCALL_EXIT => {
                let code = frame_slice[0];
                #[cfg(feature = "task-smoke")]
                {
                    crate::console::print(format_args!("capax: task exit code={}\n", code));
                    return crate::sched::terminate_current_with_status(frame as usize, code as u32)
                        as *mut u64;
                }
                #[cfg(not(feature = "task-smoke"))]
                {
                    crate::console::print(format_args!("capax: user exit code={}\n", code));
                    crate::arch::halt_forever()
                }
            }
            SYSCALL_FORK => {
                #[cfg(feature = "task-smoke")]
                {
                    return arm64_fork(frame);
                }
                #[cfg(not(feature = "task-smoke"))]
                {
                    frame_slice[0] = SYSCALL_ERROR;
                    frame
                }
            }
            SYSCALL_THREAD_EXIT => {
                #[cfg(feature = "task-smoke")]
                {
                    return crate::sched::thread_exit_current(frame as usize, frame_slice[0] as u32)
                        as *mut u64;
                }
                #[cfg(not(feature = "task-smoke"))]
                {
                    frame_slice[0] = SYSCALL_ERROR;
                    frame
                }
            }
            SYSCALL_UPCALL_RETURN => {
                #[cfg(feature = "task-smoke")]
                {
                    let _ = crate::upcall::return_current(frame as usize);
                }
                frame
            }
            other => {
                #[cfg(feature = "task-smoke")]
                {
                    let args = [
                        frame_slice[0] as usize,
                        frame_slice[1] as usize,
                        frame_slice[2] as usize,
                        frame_slice[3] as usize,
                        frame_slice[4] as usize,
                        frame_slice[5] as usize,
                    ];
                    if let Some(result) = crate::syscall::try_dispatch(other, args) {
                        if result == crate::syscall::SYSCALL_BLOCKED {
                            frame_slice[0] = Error::WouldBlock.as_wire() as u64;
                            return crate::sched::block_current(frame as usize) as *mut u64;
                        }
                        frame_slice[0] = result as u64;
                        return frame;
                    }
                }
                let _ = other;
                frame_slice[0] = SYSCALL_ERROR;
                frame
            }
        },
        0x24 => {
            // Data abort from a lower EL. ESR.ISS.WnR is bit 6; permission
            // faults have DFSC 0x0d..0x0f, while translation faults do not.
            let fs = esr & 0x3f;
            let write_protection = esr & (1 << 6) != 0 && fs >= 0x0d && fs <= 0x0f;
            let far = read_far();
            #[cfg(feature = "task-smoke")]
            {
                if write_protection && super::mmu::handle_cow_write_fault(far) {
                    return frame;
                }
            }
            report_user_exception(esr, far, read_elr(), write_protection);
            #[cfg(feature = "task-smoke")]
            {
                crate::console::print(format_args!("capax: task fault terminated\n"));
                return crate::sched::terminate_current_with_status(frame as usize, 139)
                    as *mut u64;
            }
            #[cfg(not(feature = "task-smoke"))]
            {
                crate::arch::halt_forever()
            }
        }
        0x20 => {
            report_user_exception(esr, read_far(), read_elr(), false);
            #[cfg(feature = "task-smoke")]
            {
                crate::console::print(format_args!("capax: task fault terminated\n"));
                return crate::sched::terminate_current_with_status(frame as usize, 139)
                    as *mut u64;
            }
            #[cfg(not(feature = "task-smoke"))]
            {
                crate::arch::halt_forever()
            }
        }
        _ => {
            crate::console::print(format_args!(
                "capax: user exception esr={:#x} elr={:#x}\n",
                esr,
                read_elr()
            ));
            #[cfg(feature = "task-smoke")]
            {
                return crate::sched::terminate_current_with_status(frame as usize, 139)
                    as *mut u64;
            }
            #[cfg(not(feature = "task-smoke"))]
            {
                crate::arch::halt_forever()
            }
        }
    }
}

/// Rust side of the shared EL1/EL0 IRQ trap entry. Returns the frame pointer
/// whose register image must be resumed.
#[no_mangle]
pub extern "C" fn arm64_irq_dispatch(frame: *mut u64) -> *mut u64 {
    #[cfg(feature = "sched-smoke")]
    {
        return super::sched::timer_interrupt(frame as usize) as *mut u64;
    }
    #[cfg(not(feature = "sched-smoke"))]
    {
        let _ = frame;
        crate::console::print(format_args!("capax: unexpected IRQ\n"));
        crate::arch::halt_forever()
    }
}

/// Unhandled vectors (current EL, IRQ, FIQ, SError, AArch32 lower EL).
#[no_mangle]
pub extern "C" fn arm64_unhandled_dispatch() -> ! {
    let esr: u64;
    let elr: u64;
    let far: u64;
    let spsr: u64;
    let current_el: u64;
    unsafe {
        core::arch::asm!("mrs {0}, esr_el1", out(reg) esr, options(nomem, nostack));
        core::arch::asm!("mrs {0}, elr_el1", out(reg) elr, options(nomem, nostack));
        core::arch::asm!("mrs {0}, far_el1", out(reg) far, options(nomem, nostack));
        core::arch::asm!("mrs {0}, spsr_el1", out(reg) spsr, options(nomem, nostack));
        core::arch::asm!("mrs {0}, CurrentEL", out(reg) current_el, options(nomem, nostack));
    }
    crate::console::print(format_args!(
        "capax: unhandled exception esr={:#x} elr={:#x} far={:#x} spsr={:#x} el={}\n",
        esr,
        elr,
        far,
        spsr,
        (current_el >> 2) & 3
    ));
    crate::arch::halt_forever()
}

#[cfg(all(
    not(feature = "user-fault-smoke"),
    not(feature = "task-guard-smoke"),
    not(feature = "task-badptr-smoke"),
    not(feature = "task-timer-smoke"),
    not(feature = "task-tlb-smoke"),
    not(feature = "task-ipc-smoke"),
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

#[cfg(feature = "task-ipc-smoke")]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled EL0 IPC payload within .rodata.
    unsafe {
        (
            core::ptr::addr_of!(capax_user_ipc_start) as usize,
            core::ptr::addr_of!(capax_user_ipc_end) as usize,
        )
    }
}

#[cfg(feature = "smp-ipc-smoke")]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled cross-core IPC payload.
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
    // SAFETY: the code frame is freshly allocated, zeroed, and identity mapped
    // while the kernel root is active; source and destination do not overlap.
    unsafe {
        core::ptr::copy_nonoverlapping(start as *const u8, code_frame as usize as *mut u8, length);
    }
    if !aspace.map_page(USER_CODE_64, code_frame, false, true) {
        return false;
    }
    if !aspace.map_page(USER_STACK_TOP_64 - USER_PAGE_SIZE, stack_frame, true, false) {
        return false;
    }
    if aspace.page_present(USER_SPACE_BASE_64)
        || aspace.page_present(USER_SPACE_END_64 - USER_PAGE_SIZE)
    {
        return false;
    }
    true
}

pub(crate) fn install_vectors() {
    // SAFETY: address of the aligned vector table; no reference is created.
    let vectors = unsafe { core::ptr::addr_of!(arm64_vectors) } as usize as u64;
    if vectors & 0x7ff != 0 {
        panic!("arm64: vector table is not 2 KiB aligned");
    }
    // SAFETY: VBAR_EL1 is an EL1 system register and the table is mapped.
    unsafe {
        asm!(
            "msr vbar_el1, {0}",
            in(reg) vectors,
            options(nostack, preserves_flags),
        );
        asm!("isb", options(nostack));
    }
}

/// Create the user address space and enter EL0. Halt if the test returns.
pub fn run() {
    let aspace = match build_user_address_space() {
        Some(aspace) => aspace,
        None => panic!("arm64: failed to create user address space"),
    };
    install_vectors();
    crate::console::print(format_args!("capax: user guards=ok\n"));
    crate::console::print(format_args!("capax: entering user mode\n"));
    // SAFETY: vectors and user root are installed, the user stack is mapped,
    // and the kernel mappings in the new TTBR0 root are supervisor-only.
    unsafe {
        arm64_enter_user(
            aspace.root(),
            USER_CODE_64,
            USER_STACK_TOP_64,
            kernel_stack_top(),
        );
    }
    crate::arch::halt_forever()
}

/// M2.5 feature-gated user-task smoke: one scheduled EL0 task plus idle. The
/// user task exits or faults and the scheduler continues with the idle kernel
/// thread instead of halting the kernel.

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
            USER_CODE_64,
            USER_STACK_TOP_64,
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
        (USER_STACK_TOP_64 - USER_PAGE_SIZE) as usize,
    );
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("failed to create task idle thread");
    }
    if crate::sched::create_user_thread(1, aspace.root() as usize, USER_CODE_64, USER_STACK_TOP_64)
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
    if crate::sched::create_user_thread(1, aspace.root() as usize, USER_CODE_64, USER_STACK_TOP_64)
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
        USER_CODE_64,
        USER_STACK_TOP_64,
    )
    .is_none()
    {
        panic!("failed to create guard task");
    }
    if crate::sched::create_user_thread(
        1,
        hello_aspace.root() as usize,
        USER_CODE_64,
        USER_STACK_TOP_64,
    )
    .is_none()
    {
        panic!("failed to create hello task");
    }
    crate::console::print(format_args!("capax: task multi starting\n"));
    crate::sched::start()
}

#[cfg(feature = "smp-ipc-smoke")]
pub fn run_smp_ipc_smoke() {
    let aspace = build_user_address_space().expect("failed to build smp ipc image");
    crate::arch::sched_prepare();
    if !crate::percpu::is_online(1) {
        panic!("smp ipc: CPU1 is offline");
    }
    let user = match crate::sched::create_user_thread(
        1,
        aspace.root() as usize,
        USER_CODE_64,
        USER_STACK_TOP_64,
    ) {
        Some(user) => user,
        None => panic!("failed to create smp ipc user thread"),
    };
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
            USER_CODE_64 as u64,
            USER_STACK_TOP_64 as u64,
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

#[cfg(feature = "smp-exec-smoke")]
const SMP_EXEC_THREADS_PER_CPU: usize = 2;

#[cfg(feature = "smp-exec-smoke")]
pub fn run_smp_exec_smoke() -> ! {
    let bytes = crate::initrd::find(b"execstress").unwrap_or_else(|| {
        crate::console::print(format_args!(
            "capax: execstress image missing from initrd\n"
        ));
        panic!("arm64: execstress image missing");
    });
    crate::arch::sched_prepare();
    for cpu in 0..capax_abi::MAX_CPUS {
        if !crate::percpu::is_online(cpu) {
            continue;
        }
        for _ in 0..SMP_EXEC_THREADS_PER_CPU {
            let (root, entry) = load_user_image(bytes).unwrap_or_else(|| {
                crate::console::print(format_args!("capax: execstress ELF invalid\n"));
                panic!("arm64: invalid execstress ELF");
            });
            let process = crate::process::create_process()
                .expect("arm64: failed to create execstress process");
            if crate::sched::create_user_thread_for_process_on(
                cpu,
                1,
                process,
                root,
                entry,
                USER_STACK_TOP_64,
            )
            .is_none()
            {
                panic!("arm64: failed to create execstress thread");
            }
        }
    }
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("arm64: failed to create smp exec idle thread");
    }
    crate::console::print(format_args!("capax: smp exec starting\n"));
    crate::sched::start()
}

#[cfg(feature = "task-smoke")]
pub fn run_task_smoke() {
    let aspace = build_user_address_space().expect("arm64: failed to build user task image");
    crate::arch::sched_prepare();
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("arm64: failed to create task idle thread");
    }
    if crate::sched::create_user_thread(1, aspace.root() as usize, USER_CODE_64, USER_STACK_TOP_64)
        .is_none()
    {
        panic!("arm64: failed to create user task");
    }
    crate::console::print(format_args!("capax: task starting\n"));
    crate::sched::start()
}

#[cfg(feature = "task-smoke")]
fn load_init_address_space(bytes: &[u8], image: &ElfImage) -> Option<mmu::UserAddressSpace> {
    let mut aspace = mmu::UserAddressSpace::new()?;
    for segment in image.segments() {
        let page_start = segment.vaddr & !(USER_PAGE_SIZE - 1);
        let page_end = (segment.vaddr + segment.memsz + USER_PAGE_SIZE - 1) & !(USER_PAGE_SIZE - 1);
        let file_end = segment.vaddr + segment.filesz;
        let mut page = page_start;
        while page < page_end {
            let frame = crate::memory::alloc_zeroed_page()?;
            let copy_start = core::cmp::max(page, segment.vaddr);
            let copy_end = core::cmp::min(page + USER_PAGE_SIZE, file_end);
            if copy_start < copy_end {
                let source = segment.offset + (copy_start - segment.vaddr);
                let destination = copy_start - page;
                let count = (copy_end - copy_start) as usize;
                // SAFETY: the ELF parser validated the file range; the target
                // is a freshly allocated zeroed identity-mapped frame.
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        bytes.as_ptr().add(source as usize),
                        (frame as usize + destination as usize) as *mut u8,
                        count,
                    );
                }
            }
            let writable = segment.flags & PF_W != 0;
            let executable = segment.flags & PF_X != 0;
            if !aspace.map_page(page, frame, writable, executable) {
                return None;
            }
            page += USER_PAGE_SIZE;
        }
    }
    let mut stack_page = USER_STACK_TOP_64 - USER_STACK_PAGES_64 * USER_PAGE_SIZE;
    while stack_page < USER_STACK_TOP_64 {
        let stack_frame = crate::memory::alloc_zeroed_page()?;
        if !aspace.map_page(stack_page, stack_frame, true, false) {
            return None;
        }
        stack_page += USER_PAGE_SIZE;
    }
    Some(aspace)
}

#[cfg(feature = "task-smoke")]
pub fn load_user_image(bytes: &[u8]) -> Option<(usize, u64)> {
    let image = parse_elf64(bytes, USER_SPACE_BASE_64, USER_SPACE_END_64, 183).ok()?;
    let aspace = load_init_address_space(bytes, &image)?;
    Some((aspace.root() as usize, image.entry()))
}

#[cfg(feature = "init-smoke")]
pub fn run_init_smoke() -> ! {
    let bytes = crate::initrd::find(b"init").unwrap_or_else(|| {
        crate::console::print(format_args!("capax: init image missing from initrd\n"));
        panic!("arm64: init image missing");
    });
    let (root, entry) = load_user_image(bytes).unwrap_or_else(|| {
        crate::console::print(format_args!("capax: init ELF invalid\n"));
        panic!("arm64: invalid init ELF");
    });
    crate::arch::sched_prepare();
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("arm64: failed to create init idle thread");
    }
    let process = match crate::process::create_process() {
        Some(process) => process,
        None => panic!("arm64: failed to create init process"),
    };
    let directory = match crate::process::create_device_directory(process) {
        Ok(handle) => handle,
        Err(_) => panic!("arm64: failed to create init device directory"),
    };
    if directory.raw() != capax_abi::BOOTSTRAP_CAP0 {
        panic!("arm64: init device directory is not bootstrap cap0");
    }
    if crate::sched::create_user_thread_for_process(1, process, root, entry, USER_STACK_TOP_64)
        .is_none()
    {
        panic!("arm64: failed to create init thread");
    }
    crate::console::print(format_args!("capax: init starting\n"));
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
    if !aspace.map_page(USER_CODE_64, frame, false, true) {
        return false;
    }
    let root = aspace.root() as usize;
    mmu::destroy_user_address_space(root);
    crate::memory::free_frame_count() == before
}
