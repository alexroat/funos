//! arm64 scheduler/timer bring-up support.
//!
//! Uses the QEMU virt GICv2 and the non-secure physical generic timer. Kernel
//! threads run at EL1 with SP_EL1 selected; the same trap-frame entry is used
//! for timer IRQs from EL1 and (for later user threads) EL0.

use core::arch::asm;

#[cfg(feature = "task-smoke")]
use super::mmu;
use super::user;

core::arch::global_asm!(include_str!("sched.S"));

const FRAME_SIZE: u64 = 816;
const TIMER_IRQ: u32 = 30;
const GIC_SPURIOUS: u32 = 1023;

const GICD_CTLR: u64 = 0x0000;
const GICD_ISENABLER0: u64 = 0x0100;
const GICD_IGROUPR0: u64 = 0x0080;
const GICD_IPRIORITYR: u64 = 0x0400;
const GICC_CTLR: u64 = 0x0000;
const GICC_PMR: u64 = 0x0004;
const GICC_IAR: u64 = 0x000c;
const GICC_EOIR: u64 = 0x0010;

const GICD_BASE: u64 = crate::platform::qemu_virt::GICD_BASE as u64;
const GICC_BASE: u64 = crate::platform::qemu_virt::GICC_BASE as u64;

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

fn read32(address: u64) -> u32 {
    // SAFETY: GIC registers are mapped Device-nGnRnE in the kernel root.
    unsafe { (address as *const u32).read_volatile() }
}

fn write32(address: u64, value: u32) {
    // SAFETY: same Device mapping contract as read32.
    unsafe { (address as *mut u32).write_volatile(value) }
}

fn write8(address: u64, value: u8) {
    // SAFETY: GIC priority registers are byte-addressable in the mapped page.
    unsafe { (address as *mut u8).write_volatile(value) }
}

fn init_gic() {
    // QEMU's direct-boot EL1 is the platform secure state. Keep the timer PPI
    // in Group 0 and enable Group 0 in the distributor/CPU interface.
    write32(GICD_BASE + GICD_IGROUPR0, 0);
    write8(GICD_BASE + GICD_IPRIORITYR + TIMER_IRQ as u64, 0x80);
    write32(GICD_BASE + GICD_ISENABLER0, 1 << TIMER_IRQ);
    write32(GICD_BASE + GICD_CTLR, 1);
    write32(GICC_BASE + GICC_PMR, 0xff);
    write32(GICC_BASE + GICC_CTLR, 1);
}

extern "C" {
    fn arm64_thread_trampoline();
    fn arm64_scheduler_start(context: u64) -> !;
}

fn read_cntfrq() -> u64 {
    let value: u64;
    // SAFETY: CNTFRQ_EL0 is the architected counter frequency register.
    unsafe {
        asm!("mrs {0}, cntfrq_el0", out(reg) value, options(nomem, nostack, preserves_flags));
    }
    value
}

fn timer_interval() -> u64 {
    let frequency = read_cntfrq();
    let interval = frequency / 100;
    if interval == 0 {
        1
    } else {
        interval
    }
}

fn timer_rearm() {
    let interval = timer_interval();
    // SAFETY: CNTP_TVAL_EL0 programs the non-secure physical timer. Writing it
    // reloads the down-counter and clears the interrupt condition.
    unsafe {
        asm!(
            "msr cntp_tval_el0, {0}",
            in(reg) interval,
            options(nomem, nostack, preserves_flags),
        );
    }
}

fn timer_start() {
    // SAFETY: CNTP_CTL_EL0 enables the non-secure physical timer for EL1.
    unsafe {
        asm!(
            "msr cntp_ctl_el0, xzr",
            options(nomem, nostack, preserves_flags)
        );
    }
    timer_rearm();
    // ENABLE=1, IMASK=0.
    unsafe {
        asm!(
            "mov x0, #1",
            "msr cntp_ctl_el0, x0",
            out("x0") _,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Install vectors and start the 100 Hz generic timer / GIC path.
pub fn sched_prepare() {
    user::install_vectors();
    init_gic();
    timer_start();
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
#[cfg(feature = "task-smoke")]
pub fn sched_activate(address_space: usize, _stack_top: u64) {
    let root = if address_space == 0 {
        mmu::kernel_root()
    } else {
        address_space as u64
    };
    mmu::switch_root(root);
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
pub fn sched_reset_user_context(context: usize, user_entry: u64, user_stack: u64) -> bool {
    if context == 0 || context & 0xf != 0 {
        return false;
    }
    let frame = TrapFrame::new_user(user_entry, user_stack);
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

/// Timer IRQ path from the shared trap entry. Returns the frame to resume.
pub fn timer_interrupt(frame: usize) -> usize {
    let intid = read32(GICC_BASE + GICC_IAR);
    if intid == GIC_SPURIOUS {
        return frame;
    }
    write32(GICC_BASE + GICC_EOIR, intid);
    if intid != TIMER_IRQ {
        return frame;
    }
    timer_rearm();
    crate::sched::on_timer(frame)
}
