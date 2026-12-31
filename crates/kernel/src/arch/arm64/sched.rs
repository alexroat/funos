//! arm64 scheduler/timer bring-up support.
//!
//! Uses the QEMU virt GICv2 and the non-secure physical generic timer. Kernel
//! threads run at EL1 with SP_EL1 selected; the same trap-frame entry is used
//! for timer IRQs from EL1 and (for later user threads) EL0.

use core::arch::asm;

#[cfg(feature = "task-smoke")]
use super::mmu;
use super::timer;
use super::user;

core::arch::global_asm!(include_str!("sched.S"));

const FRAME_SIZE: u64 = 816;

#[repr(C)]
struct TrapFrame {
    x: [u64; 31],
    fpcr: u64,
    fpsr: u64,
    elr: u64,
    spsr: u64,
    sp_el0: u64,
    _pad: [u64; 2],
    q: [u64; 64],
}

/// Copy the complete user trap frame (x0-x30, FP/SIMD, PC, PSTATE, SP) into
/// the caller's opaque buffer. Used by the generic upcall mechanism.
#[cfg(feature = "task-smoke")]
pub fn upcall_save(context: usize, out: &mut [u8]) -> bool {
    let size = core::mem::size_of::<TrapFrame>();
    if context == 0 || context & 0xf != 0 || out.len() < size {
        return false;
    }
    // SAFETY: context is a valid trap frame and out is at least frame-sized.
    unsafe {
        core::ptr::copy_nonoverlapping(context as *const u8, out.as_mut_ptr(), size);
    }
    true
}

/// Install an upcall entry on a saved user frame. The original frame is saved
/// separately by the caller. The user stack is preserved; the handler receives
/// the bit set in x0 and returns to the supplied user link address in x30.
#[cfg(feature = "task-smoke")]
pub fn upcall_install(context: usize, entry: u64, link: u64, bits: u64) -> bool {
    if context == 0 || context & 0xf != 0 || entry == 0 || link == 0 {
        return false;
    }
    // SAFETY: context is a valid trap frame owned by the selected thread.
    let frame = unsafe { &mut *(context as *mut TrapFrame) };
    frame.x[0] = bits;
    frame.x[1] = 0;
    frame.x[30] = link;
    frame.elr = entry;
    frame.spsr = 0;
    true
}

/// Restore the frame saved before an upcall, from the user return stub.
#[cfg(feature = "task-smoke")]
pub fn upcall_restore(context: usize, saved: &[u8]) -> bool {
    let size = core::mem::size_of::<TrapFrame>();
    if context == 0 || context & 0xf != 0 || saved.len() < size {
        return false;
    }
    // SAFETY: both sides are frame-sized and context is the current trap frame.
    unsafe {
        core::ptr::copy_nonoverlapping(saved.as_ptr(), context as *mut u8, size);
    }
    true
}

impl TrapFrame {
    fn new_user(entry: u64, user_stack: u64) -> TrapFrame {
        TrapFrame {
            x: [0; 31],
            fpcr: 0,
            fpsr: 0,
            elr: entry,
            spsr: 0, // EL0t, DAIF unmasked
            sp_el0: user_stack,
            _pad: [0; 2],
            q: [0; 64],
        }
    }

    fn new_thread(entry: u64) -> TrapFrame {
        TrapFrame {
            x: [0; 31],
            fpcr: 0,
            fpsr: 0,
            elr: entry,
            // EL1h, DAIF unmasked. The thread uses SP_EL1.
            spsr: 0x5,
            sp_el0: 0,
            _pad: [0; 2],
            q: [0; 64],
        }
    }
}

extern "C" {
    fn arm64_thread_trampoline();
    fn arm64_scheduler_start(context: u64) -> !;
}

/// Install vectors and start the 100 Hz generic timer / GIC path.
pub fn sched_prepare() {
    user::install_vectors();
    timer::init_distributor();
    timer::init_cpu_interface();
    timer::start_local_timer();
}

/// Build the initial kernel-mode trap frame at the top of a new thread stack.
pub fn sched_build_context(
    _thread_id: usize,
    _entry: usize,
    _arg: usize,
    stack_top: u64,
) -> Option<usize> {
    if core::mem::size_of::<TrapFrame>() as u64 != FRAME_SIZE
        || stack_top < FRAME_SIZE
        || stack_top & 0xf != 0
    {
        return None;
    }
    let context = stack_top - FRAME_SIZE;
    let frame = TrapFrame::new_thread(arm64_thread_trampoline as usize as u64);
    // SAFETY: the stack was just allocated; the top frame area is unused and
    // matches the assembly save/restore layout.
    unsafe {
        (context as *mut TrapFrame).write(frame);
    }
    Some(context as usize)
}

/// Activate a thread before its frame is restored. On arm64 the kernel stack
/// pointer is part of the restored frame and a single user address space is
/// active in this slice, so no extra CPU state must be programmed.
pub fn sched_set_tls(tls: usize) {
    // SAFETY: TPIDR_EL0 is the EL0 thread pointer; each thread may set its own
    // opaque value. The scheduler restores it on every activation.
    unsafe {
        asm!("msr tpidr_el0, {0}", in(reg) tls);
    }
}

#[cfg(feature = "task-smoke")]
pub fn sched_activate(address_space: usize, _stack_top: u64) {
    let root = if address_space == 0 {
        mmu::kernel_root()
    } else {
        address_space as u64
    };
    mmu::switch_root(root);
}

/// Clone the current full trap frame onto a new kernel stack and return the
/// child at the same user PC with x0 = 0 (the fork child return value).
#[cfg(feature = "task-smoke")]
pub fn sched_build_cloned_user_context(
    _thread_id: usize,
    source: usize,
    stack_top: u64,
) -> Option<usize> {
    if stack_top < FRAME_SIZE || stack_top & 0xf != 0 || source == 0 {
        return None;
    }
    let context = stack_top - FRAME_SIZE;
    // SAFETY: source is the current 816-byte saved trap frame and context is
    // the top of a freshly allocated zeroed kernel stack.
    unsafe {
        core::ptr::copy_nonoverlapping(
            source as *const u8,
            context as *mut u8,
            FRAME_SIZE as usize,
        );
        let frame = &mut *(context as *mut TrapFrame);
        frame.x[0] = 0;
    }
    Some(context as usize)
}

/// Build the initial EL0 task frame at the top of a new kernel stack.
#[cfg(feature = "task-smoke")]
pub fn sched_build_user_context(
    _thread_id: usize,
    user_entry: u64,
    user_stack: u64,
    stack_top: u64,
) -> Option<usize> {
    if core::mem::size_of::<TrapFrame>() as u64 != FRAME_SIZE
        || stack_top < FRAME_SIZE
        || stack_top & 0xf != 0
    {
        return None;
    }
    let context = stack_top - FRAME_SIZE;
    let frame = TrapFrame::new_user(user_entry, user_stack);
    // SAFETY: the kernel stack was just allocated; the top frame area is unused
    // and matches the shared assembly save/restore layout.
    unsafe {
        (context as *mut TrapFrame).write(frame);
    }
    Some(context as usize)
}

/// Rewrite an existing kernel-stack trap frame to enter a fresh user image.
/// Exec uses this after switching the private address space; the current
/// thread and kernel stack stay the same.
#[cfg(feature = "task-smoke")]
pub fn sched_reset_user_context(context: usize, user_entry: u64, user_stack: u64, x0: u64) -> bool {
    if context == 0 || context & 0xf != 0 {
        return false;
    }
    let mut frame = TrapFrame::new_user(user_entry, user_stack);
    frame.x[0] = x0;
    // SAFETY: context is the current frame pointer supplied by the lower-EL
    // sync dispatcher and has the shared 816-byte TrapFrame layout.
    unsafe {
        (context as *mut TrapFrame).write(frame);
    }
    true
}

/// Jump into the first thread's saved frame.
pub fn sched_start_context(context: usize) -> ! {
    // SAFETY: the context is a valid saved TrapFrame.
    unsafe { arm64_scheduler_start(context as u64) }
}

/// Idle/exit loop; WFI with interrupts enabled waits for the next timer tick.
pub fn sched_wait_for_interrupt() {
    // SAFETY: WFI is the architectural idle instruction; the thread frame has
    // interrupts unmasked.
    unsafe {
        asm!("wfi", options(nomem, nostack, preserves_flags));
    }
}

/// Timer/SGI IRQ path from the shared trap entry. Returns the frame to resume.
pub fn timer_interrupt(frame: usize) -> usize {
    let intid = timer::acknowledge_irq();
    match intid {
        timer::TIMER_IRQ => {
            timer::rearm_local_timer();
            crate::sched::on_timer(frame)
        }
        timer::RESCHEDULE_SGI => crate::smp::handle_ipi(frame),
        _ if intid >= 32 => {
            #[cfg(feature = "task-smoke")]
            {
                crate::device_irq::handle_spi(intid);
                if crate::sched::need_resched_current() {
                    return crate::sched::reschedule_current(frame);
                }
            }
            frame
        }
        _ => frame,
    }
}
