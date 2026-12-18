//! arm32 scheduler/timer bring-up support.
//!
//! QEMU virt provides a GICv2 and the ARMv7 physical generic timer. Kernel
//! threads run in SVC mode; the IRQ entry saves each thread's SVC context on
//! its own stack and uses a transient IRQ stack for the handler.

use core::arch::asm;

#[cfg(feature = "task-smoke")]
use super::mmu;
use super::user;

core::arch::global_asm!(include_str!("sched.S"));

const FRAME_SIZE: u32 = 80;
const TIMER_IRQ: u32 = 30;
const GIC_SPURIOUS: u32 = 1023;
const KERNEL_SVC_CPSR: u32 = 0x13;

const GICD_CTLR: u32 = 0x0000;
const GICD_SGIR: u32 = 0x0f00;
const GICD_ISENABLER0: u32 = 0x0100;
const GICD_IGROUPR0: u32 = 0x0080;
const GICD_IPRIORITYR: u32 = 0x0400;
const GICC_CTLR: u32 = 0x0000;
const GICC_PMR: u32 = 0x0004;
const GICC_IAR: u32 = 0x000c;
const GICC_EOIR: u32 = 0x0010;
const SGI_IRQ: u32 = 0;

const GICD_BASE: u32 = crate::platform::qemu_virt::GICD_BASE as u32;
const GICC_BASE: u32 = crate::platform::qemu_virt::GICC_BASE as u32;

#[repr(C)]
struct TrapFrame {
    r: [u32; 13],
    lr_svc: u32,
    sp_svc: u32,
    pc: u32,
    cpsr: u32,
    lr_usr: u32,
    sp_usr: u32,
    pad: u32,
}

impl TrapFrame {
    #[cfg(feature = "task-smoke")]
    fn new_user_task(
        trampoline: u32,
        user_entry: u32,
        user_stack: u32,
        stack_top: u32,
    ) -> TrapFrame {
        let mut frame = TrapFrame::new_thread(trampoline, stack_top);
        frame.r[0] = user_entry;
        frame.r[1] = user_stack;
        // The SVC trampoline starts with IRQ/FIQ masked, then sets the user
        // SPSR to USR with IRQ enabled (FIQ masked).
        frame.cpsr = 0xd3;
        frame
    }

    fn new_thread(trampoline: u32, stack_top: u32) -> TrapFrame {
        TrapFrame {
            r: [0; 13],
            lr_svc: 0,
            sp_svc: stack_top,
            pc: trampoline,
            cpsr: KERNEL_SVC_CPSR,
            lr_usr: 0,
            sp_usr: 0,
            pad: 0,
        }
    }
}

fn read32(address: u32) -> u32 {
    // SAFETY: GIC registers are mapped Device in the kernel root.
    unsafe { (address as *const u32).read_volatile() }
}

fn write32(address: u32, value: u32) {
    // SAFETY: same Device mapping contract as read32.
    unsafe { (address as *mut u32).write_volatile(value) }
}

fn write8(address: u32, value: u8) {
    // SAFETY: GIC priority registers are byte-addressable.
    unsafe { (address as *mut u8).write_volatile(value) }
}

fn init_local_gic() {
    // QEMU direct-boot EL1 is the platform secure state. Use Group 0. GICv2
    // PPI/SGI configuration is banked per CPU, so each AP repeats this.
    write32(GICD_BASE + GICD_IGROUPR0, 0);
    write8(GICD_BASE + GICD_IPRIORITYR + TIMER_IRQ, 0x80);
    write8(GICD_BASE + GICD_IPRIORITYR + SGI_IRQ, 0x80);
    write32(
        GICD_BASE + GICD_ISENABLER0,
        (1 << TIMER_IRQ) | (1 << SGI_IRQ),
    );
    write32(GICC_BASE + GICC_PMR, 0xff);
    write32(GICC_BASE + GICC_CTLR, 1);
}

fn init_gic() {
    init_local_gic();
    write32(GICD_BASE + GICD_CTLR, 1);
}

/// Enable global Group 0 forwarding before secondary CPUs are started.
pub fn init_gic_distributor() {
    write32(GICD_BASE + GICD_CTLR, 1);
}

/// Configure this AP's banked timer/SGI PPIs and CPU interface.
pub fn init_secondary_gic() {
    init_local_gic();
}

/// Start this AP's 100 Hz generic timer.
pub fn start_secondary_timer() {
    timer_start();
}

/// Send a reschedule SGI to one CPU.
pub fn send_sgi(target_cpu: usize) {
    if target_cpu >= funos_abi::MAX_CPUS {
        return;
    }
    let target = (1u32 << target_cpu) << 16;
    write32(GICD_BASE + GICD_SGIR, target | SGI_IRQ);
    // SAFETY: make the distributor write visible before continuing.
    unsafe {
        asm!("dsb", options(nostack, preserves_flags));
    }
}

fn read_cntfrq() -> u32 {
    let value: u32;
    // SAFETY: CNTFRQ is the architected generic-timer frequency register.
    unsafe {
        asm!(
            "mrc p15, 0, {0}, c14, c0, 0",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

fn timer_interval() -> u32 {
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
    // SAFETY: CNTP_TVAL (c14, c2, 0) reloads the physical timer down-counter.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c14, c2, 0",
            in(reg) interval,
            options(nomem, nostack, preserves_flags),
        );
    }
}

fn timer_start() {
    // SAFETY: CNTP_CTL (c14, c2, 1): disable, load TVAL, then enable with
    // IMASK=0.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c14, c2, 1",
            in(reg) 0u32,
            options(nomem, nostack, preserves_flags),
        );
    }
    timer_rearm();
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c14, c2, 1",
            in(reg) 1u32,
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
    if core::mem::size_of::<TrapFrame>() as u32 != FRAME_SIZE
        || stack_top < FRAME_SIZE as u64
        || stack_top & 0xf != 0
        || stack_top > u32::MAX as u64
    {
        return None;
    }
    let context = stack_top - FRAME_SIZE as u64;
    let frame = TrapFrame::new_thread(arm32_thread_trampoline as usize as u32, stack_top as u32);
    // SAFETY: the stack was just allocated; the top frame area is unused and
    // matches the assembly save/restore layout.
    unsafe {
        (context as *mut TrapFrame).write(frame);
    }
    Some(context as usize)
}

/// Build the initial kernel trampoline frame for an arm32 user task. The
/// trampoline drops to USR with user interrupts masked; the idle kernel thread
/// receives timer interrupts. User-mode timer preemption on arm32 is not yet
/// part of this slice.
#[cfg(feature = "task-smoke")]
pub fn sched_build_user_context(
    _thread_id: usize,
    user_entry: u64,
    user_stack: u64,
    stack_top: u64,
) -> Option<usize> {
    if core::mem::size_of::<TrapFrame>() as u32 != FRAME_SIZE
        || stack_top < FRAME_SIZE as u64
        || stack_top & 0xf != 0
        || stack_top > u32::MAX as u64
        || user_entry > u32::MAX as u64
        || user_stack > u32::MAX as u64
    {
        return None;
    }
    let context = stack_top - FRAME_SIZE as u64;
    let frame = TrapFrame::new_user_task(
        arm32_user_task_trampoline as usize as u32,
        user_entry as u32,
        user_stack as u32,
        stack_top as u32,
    );
    // SAFETY: the kernel stack was just allocated; the top frame area is unused
    // and matches the assembly save/restore layout.
    unsafe {
        (context as *mut TrapFrame).write(frame);
    }
    Some(context as usize)
}

/// Activation is a no-op on arm32 for this slice; per-thread TSS-like state is
/// not required because user tasks run with IRQ masked.
#[cfg(feature = "task-smoke")]
pub fn sched_activate(address_space: usize, _stack_top: u64) {
    let root = if address_space == 0 {
        mmu::kernel_root()
    } else {
        address_space as u32
    };
    mmu::switch_root(root);
}

/// Abandon the current SVC context and resume a saved frame.
#[cfg(feature = "task-smoke")]
pub fn sched_switch_to_frame(context: usize) -> ! {
    // SAFETY: the context is a valid scheduler TrapFrame.
    unsafe { arm32_scheduler_start(context as u32) }
}

/// Jump into the first thread's saved frame.
pub fn sched_start_context(context: usize) -> ! {
    // SAFETY: the context is a valid saved TrapFrame.
    unsafe { arm32_scheduler_start(context as u32) }
}

/// Idle/exit loop; WFI with interrupts enabled waits for the next timer tick.
pub fn sched_wait_for_interrupt() {
    // SAFETY: the thread's CPSR has IRQs unmasked; WFI is the architected idle.
    unsafe {
        asm!("wfi", options(nomem, nostack, preserves_flags));
    }
}

extern "C" {
    fn arm32_thread_trampoline();
    fn arm32_user_task_trampoline();
    fn arm32_scheduler_start(context: u32) -> !;
}

/// Timer IRQ path from the IRQ entry. Returns the frame to resume.
pub fn timer_interrupt(frame: usize) -> usize {
    let raw = read32(GICC_BASE + GICC_IAR);
    if raw == GIC_SPURIOUS {
        return frame;
    }
    write32(GICC_BASE + GICC_EOIR, raw);
    // GICv2 GICC_IAR includes the source CPUID in bits [12:10] for SGIs.
    let intid = raw & 0x3ff;
    if intid == TIMER_IRQ {
        timer_rearm();
        if let Some(index) = crate::percpu::current_index() {
            if Some(index) != Some(crate::percpu::boot_index()) {
                let ticks = crate::percpu::note_timer_tick(index);
                if ticks == 3 {
                    let _ = crate::percpu::mark_timer_ok(index);
                }
            }
        }
        return crate::sched::on_timer(frame);
    }
    if intid == SGI_IRQ {
        return crate::smp::handle_ipi(frame);
    }
    frame
}
