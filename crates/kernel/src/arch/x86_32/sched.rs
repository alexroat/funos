//! x86_32 scheduler/timer bring-up support.
//!
//! The 32-bit kernel uses a 12-word interrupt frame for kernel-mode traps
//! (EFLAGS, CS, EIP plus the stub's error/vector and seven GPRs). The timer
//! has the same 100 Hz PIT/PIC configuration as x86_64.

use core::arch::asm;

#[cfg(feature = "task-smoke")]
use super::mmu;
use super::user;

core::arch::global_asm!(include_str!("sched.S"));

const KERNEL_CODE_SELECTOR: u32 = 0x08;
const KERNEL_RFLAGS: u32 = 0x202;

const PIC1_CMD: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_CMD: u16 = 0xa0;
const PIC2_DATA: u16 = 0xa1;
const PIT_CHANNEL0: u16 = 0x40;
const PIT_COMMAND: u16 = 0x43;
const PIT_DIVISOR_100HZ: u16 = 11_932;

#[repr(C)]
struct KernelFrame {
    edi: u32,
    esi: u32,
    ebp: u32,
    ebx: u32,
    edx: u32,
    ecx: u32,
    eax: u32,
    vector: u32,
    error: u32,
    eip: u32,
    cs: u32,
    eflags: u32,
}

impl KernelFrame {
    const SIZE: u32 = core::mem::size_of::<KernelFrame>() as u32;

    fn new_thread(trampoline: u32) -> KernelFrame {
        KernelFrame {
            edi: 0,
            esi: 0,
            ebp: 0,
            ebx: 0,
            edx: 0,
            ecx: 0,
            eax: 0,
            vector: 0,
            error: 0,
            eip: trampoline,
            cs: KERNEL_CODE_SELECTOR,
            eflags: KERNEL_RFLAGS,
        }
    }
}

extern "C" {
    fn x86_32_thread_trampoline();
    fn x86_32_scheduler_start(context: u32) -> !;
}

fn outb(port: u16, value: u8) {
    // SAFETY: port I/O is the intended x86 mechanism for the PIC/PIT devices.
    unsafe {
        asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags),
        );
    }
}

fn io_wait() {
    outb(0x80, 0);
}

fn init_pic() {
    outb(PIC1_CMD, 0x11);
    io_wait();
    outb(PIC2_CMD, 0x11);
    io_wait();
    outb(PIC1_DATA, 0x20);
    io_wait();
    outb(PIC2_DATA, 0x28);
    io_wait();
    outb(PIC1_DATA, 0x04);
    io_wait();
    outb(PIC2_DATA, 0x02);
    io_wait();
    outb(PIC1_DATA, 0x01);
    io_wait();
    outb(PIC2_DATA, 0x01);
    io_wait();
    outb(PIC1_DATA, 0xfe);
    outb(PIC2_DATA, 0xff);
}

fn init_pit() {
    outb(PIT_COMMAND, 0x36);
    outb(PIT_CHANNEL0, (PIT_DIVISOR_100HZ & 0xff) as u8);
    outb(PIT_CHANNEL0, (PIT_DIVISOR_100HZ >> 8) as u8);
}

/// Initialize the kernel GDT/TSS/IDT and the 100 Hz PIT/PIC timer.
pub fn sched_prepare() {
    user::init_gdt_tss();
    user::init_idt();
    init_pic();
    init_pit();
}

/// Build the initial kernel-mode trap frame at the top of a new thread stack.
pub fn sched_build_context(
    _thread_id: usize,
    _entry: usize,
    _arg: usize,
    stack_top: u64,
) -> Option<usize> {
    if KernelFrame::SIZE != 48 || stack_top < KernelFrame::SIZE as u64 || stack_top & 0xf != 0 {
        return None;
    }
    let context = stack_top - KernelFrame::SIZE as u64;
    let frame = KernelFrame::new_thread(x86_32_thread_trampoline as usize as u32);
    // SAFETY: the stack was just allocated by the kernel, the unused top frame
    // area is inside it, and the layout matches the assembly restore path.
    unsafe {
        (context as *mut KernelFrame).write(frame);
    }
    Some(context as usize)
}

/// Program the per-thread ring-3 stack before the next frame is restored.
#[cfg(feature = "task-smoke")]
pub fn sched_activate(address_space: usize, stack_top: u64) {
    // TSS.RSP0 is only consumed on a ring-3->ring-0 transition. Keeping the
    // single shared TSS pointed at the last user thread prevents an AP's kernel
    // idle activation from overwriting CPU0's user trap stack. Per-AP TSS
    // descriptors are still required before APs may run user threads.
    if address_space != 0 {
        user::set_tss_esp0(stack_top as u32);
    }
    let root = if address_space == 0 {
        mmu::kernel_root()
    } else {
        address_space as u32
    };
    mmu::switch_root(root);
}

/// Build the initial ring-3 task frame at the top of a new kernel stack.
#[cfg(feature = "task-smoke")]
pub fn sched_build_user_context(
    _thread_id: usize,
    user_entry: u64,
    user_stack: u64,
    stack_top: u64,
) -> Option<usize> {
    if stack_top > u32::MAX as u64 || user_entry > u32::MAX as u64 || user_stack > u32::MAX as u64 {
        return None;
    }
    user::build_user_context(stack_top as u32, user_entry as u32, user_stack as u32)
}

/// Jump into the first thread's saved frame. Never returns to the boot stack.
pub fn sched_start_context(context: usize) -> ! {
    // SAFETY: the context points to a valid kernel stack frame built by
    // `sched_build_context` or saved by the common ISR stub.
    unsafe { x86_32_scheduler_start(context as u32) }
}

/// Idle/exit loop with interrupts enabled; the timer preempts this thread.
pub fn sched_wait_for_interrupt() {
    // SAFETY: STI/HLT is the architectural idle pair; the thread frame has IF
    // set and this also tolerates entry from a masked context.
    unsafe {
        asm!("sti", "hlt", options(nomem, nostack, preserves_flags));
    }
}

/// Acknowledge the master PIC's timer IRQ.
pub fn timer_ack() {
    outb(PIC1_CMD, 0x20);
    super::apic::eoi();
}
