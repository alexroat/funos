//! x86_64 scheduler/timer bring-up support.
//!
//! Provides the first-time kernel thread frame, the trap-frame entry used by
//! the scheduler, and the legacy PIT/PIC timer that drives preemption on QEMU's
//! `pc` machine. The scheduler policy itself lives in `capax-kernel-core`.

use core::arch::asm;

#[cfg(feature = "task-smoke")]
use super::mmu;
use super::user;

core::arch::global_asm!(include_str!("sched.S"));

const KERNEL_CODE_SELECTOR: u64 = 0x08;
const KERNEL_RFLAGS: u64 = 0x202;

const PIC1_CMD: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_CMD: u16 = 0xa0;
const PIC2_DATA: u16 = 0xa1;
const PIT_CHANNEL0: u16 = 0x40;
const PIT_COMMAND: u16 = 0x43;
const PIT_DIVISOR_100HZ: u16 = 11_932;

/// Layout of the frame produced by the kernel-mode part of the common ISR
/// stub. It matches the first 20 fields of the user InterruptFrame; a kernel
/// interrupt has no user RSP/SS frame words.
#[repr(C)]
struct KernelFrame {
    r15: u64,
    r14: u64,
    r13: u64,
    r12: u64,
    r11: u64,
    r10: u64,
    r9: u64,
    r8: u64,
    rdi: u64,
    rsi: u64,
    rbp: u64,
    rbx: u64,
    rdx: u64,
    rcx: u64,
    rax: u64,
    vector: u64,
    error: u64,
    rip: u64,
    cs: u64,
    rflags: u64,
    rsp: u64,
    ss: u64,
}

impl KernelFrame {
    const SIZE: u64 = core::mem::size_of::<KernelFrame>() as u64;

    fn new_thread(thread_id: usize, entry: u64, stack_top: u64) -> KernelFrame {
        KernelFrame {
            r15: 0,
            r14: 0,
            r13: 0,
            r12: 0,
            r11: 0,
            r10: 0,
            r9: 0,
            r8: 0,
            rdi: thread_id as u64,
            rsi: 0,
            rbp: 0,
            rbx: 0,
            rdx: 0,
            rcx: 0,
            rax: 0,
            vector: 0,
            error: 0,
            rip: entry,
            cs: KERNEL_CODE_SELECTOR,
            rflags: KERNEL_RFLAGS,
            rsp: stack_top,
            ss: 0x10,
        }
    }
}

extern "C" {
    fn x86_64_thread_trampoline();
    fn x86_64_scheduler_start(context: u64) -> !;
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

fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: port I/O is the intended x86 mechanism for the PIC devices.
    unsafe {
        asm!(
            "in al, dx",
            in("dx") port,
            lateout("al") value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

/// Unmask one legacy PIC IRQ line. Slave-PIC lines also unmask the master
/// cascade line (IRQ2); the kernel uses the PIC for the 100 Hz timer and for
/// PCI INTx routing before a general IOAPIC/MSI framework exists.
pub fn pic_unmask_irq(irq: u32) -> bool {
    if irq >= 16 {
        return false;
    }
    if irq >= 8 {
        let master = inb(PIC1_DATA);
        outb(PIC1_DATA, master & !0x04);
        let slave = inb(PIC2_DATA);
        outb(PIC2_DATA, slave & !(1u8 << (irq - 8)));
    } else {
        let mask = inb(PIC1_DATA);
        outb(PIC1_DATA, mask & !(1u8 << irq));
    }
    true
}

/// Mask one legacy PIC IRQ line. The master cascade line is left as-is; it
/// cannot generate an interrupt unless a slave line is unmasked.
pub fn pic_mask_irq(irq: u32) -> bool {
    if irq >= 16 {
        return false;
    }
    if irq >= 8 {
        let mask = inb(PIC2_DATA);
        outb(PIC2_DATA, mask | (1u8 << (irq - 8)));
    } else {
        let mask = inb(PIC1_DATA);
        outb(PIC1_DATA, mask | (1u8 << irq));
    }
    true
}

/// Acknowledge a legacy PIC interrupt. Slave interrupts require EOI to both
/// PICs; the caller also acknowledges the local APIC ExtINT delivery.
pub fn pic_eoi(irq: u32) {
    if irq >= 8 {
        outb(PIC2_CMD, 0x20);
    }
    outb(PIC1_CMD, 0x20);
}

fn init_pic() {
    // Remap the two 8259 PICs to vectors 0x20..0x2f, then unmask only IRQ0.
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
    outb(PIC1_DATA, 0xfe); // only IRQ0 (PIT channel 0)
    outb(PIC2_DATA, 0xff);
}

fn init_pit() {
    outb(PIT_COMMAND, 0x36); // channel 0, lobyte/hibyte, mode 3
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
    thread_id: usize,
    _entry: usize,
    _arg: usize,
    stack_top: u64,
) -> Option<usize> {
    if KernelFrame::SIZE != 176 || stack_top < KernelFrame::SIZE || stack_top & 0xf != 0 {
        return None;
    }
    let context = stack_top - KernelFrame::SIZE;
    let frame = KernelFrame::new_thread(
        thread_id,
        x86_64_thread_trampoline as usize as u64,
        stack_top,
    );
    // SAFETY: the stack was just allocated by the kernel, the unused top frame
    // area is inside it, and the layout matches the assembly restore path.
    unsafe {
        (context as *mut KernelFrame).write(frame);
    }
    Some(context as usize)
}

/// Program per-thread ring-3 entry state before the next frame is restored.
#[cfg(feature = "task-smoke")]
pub fn sched_activate(address_space: usize, stack_top: u64) {
    let cpu = crate::percpu::current_index().unwrap_or(0);
    user::set_tss_rsp0(cpu, stack_top);
    let root = if address_space == 0 {
        mmu::kernel_root()
    } else {
        address_space as u64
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
    user::build_user_context(stack_top, user_entry, user_stack)
}

/// Jump into the first thread's saved frame. Never returns to the boot stack.
pub fn sched_start_context(context: usize) -> ! {
    // SAFETY: the context was built by `sched_build_context` or saved by the
    // common ISR stub and points to a valid kernel stack frame.
    unsafe { x86_64_scheduler_start(context as u64) }
}

/// Idle/exit loop with interrupts enabled; the timer preempts this thread.
pub fn sched_wait_for_interrupt() {
    // SAFETY: STI then HLT is the architectural idle pair. The thread's saved
    // RFLAGS already has IF set; this makes the idle loop also safe when
    // entered from a context that masked interrupts.
    unsafe {
        asm!("sti", "hlt", options(nomem, nostack, preserves_flags));
    }
}

/// Acknowledge the master PIC's timer IRQ.
pub fn timer_ack() {
    outb(PIC1_CMD, 0x20);
    super::apic::eoi();
}
