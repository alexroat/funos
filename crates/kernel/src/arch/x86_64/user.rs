//! x86_64 user-mode smoke path (M2.3, feature-gated).
//!
//! This module builds one private user address space, maps a copied test
//! payload plus a guarded user stack, installs the first GDT/TSS/IDT, and
//! enters ring 3. The test payload calls the initial write/exit syscalls.
//! It is a bring-up path for the M2 security boundary, not the final process
//! or scheduler model (those arrive in M2.4/M3).

use core::arch::asm;
use core::sync::atomic::{AtomicBool, Ordering};

#[allow(unused_imports)]
use capax_abi::{
    SYSCALL_ERROR, SYSCALL_EXEC, SYSCALL_EXIT, SYSCALL_WRITE, USER_CODE_64, USER_PAGE_SIZE,
    USER_SPACE_BASE_64, USER_SPACE_END_64, USER_STACK_PAGES_64, USER_STACK_TOP_64,
};
#[cfg(feature = "task-smoke")]
use capax_kernel_core::elf::{parse_elf64, ElfImage, PF_W, PF_X};

use super::mmu;

core::arch::global_asm!(include_str!("user.S"));

const KERNEL_CODE_SELECTOR: u16 = 0x08;

const GDT_ENTRIES: usize = 13;
const TSS_SELECTOR: u16 = 0x28;
const TSS_SIZE: usize = 104;
const TSS_RSP0_OFFSET: usize = 4;
const TSS_IST1_OFFSET: usize = 36;
const TSS_IOMAP_BASE_OFFSET: usize = 102;

const STACK_SIZE: usize = 16 * 1024;

// The normal M2.2 kernel has no IDT/TSS/user-transition machinery. These
// statics are compiled only into the user-smoke image so the production boot
// path remains small and unchanged.
#[repr(C, packed)]
struct TablePointer {
    limit: u16,
    base: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct IdtEntry {
    offset_low: u16,
    selector: u16,
    ist: u8,
    type_attr: u8,
    offset_mid: u16,
    offset_high: u32,
    zero: u32,
}

impl IdtEntry {
    const EMPTY: IdtEntry = IdtEntry {
        offset_low: 0,
        selector: 0,
        ist: 0,
        type_attr: 0,
        offset_mid: 0,
        offset_high: 0,
        zero: 0,
    };

    fn new(handler: u64, selector: u16, ist: u8, dpl: u8) -> IdtEntry {
        IdtEntry {
            offset_low: handler as u16,
            selector,
            ist,
            type_attr: 0x8e | ((dpl & 0x3) << 5),
            offset_mid: (handler >> 16) as u16,
            offset_high: (handler >> 32) as u32,
            zero: 0,
        }
    }
}

#[derive(Clone, Copy)]
#[repr(align(16))]
#[allow(dead_code)]
struct Stack([u8; STACK_SIZE]);

#[derive(Clone, Copy)]
#[repr(align(16))]
#[allow(dead_code)]
struct Tss([u8; TSS_SIZE]);

static mut GDT: [u64; GDT_ENTRIES] = [0; GDT_ENTRIES];
static mut IDT: [IdtEntry; 256] = [IdtEntry::EMPTY; 256];
static mut TSS: [Tss; capax_abi::MAX_CPUS] = [Tss([0; TSS_SIZE]); capax_abi::MAX_CPUS];
static GDT_INITIALIZED: AtomicBool = AtomicBool::new(false);
static IDT_INITIALIZED: AtomicBool = AtomicBool::new(false);
static mut KERNEL_ENTRY_STACK: Stack = Stack([0; STACK_SIZE]);
static mut DOUBLE_FAULT_STACKS: [Stack; capax_abi::MAX_CPUS] =
    [Stack([0; STACK_SIZE]); capax_abi::MAX_CPUS];

extern "C" {
    static x86_64_isr_table: [u64; 32];
    fn x86_64_isr_80();
    #[cfg(feature = "sched-smoke")]
    fn x86_64_isr_timer();
    fn x86_64_isr_unhandled();
    #[cfg(feature = "sched-smoke")]
    fn x86_64_isr_ipi();
    #[cfg(feature = "task-smoke")]
    fn x86_64_isr_pic8();
    #[cfg(feature = "task-smoke")]
    fn x86_64_isr_pic9();
    #[cfg(feature = "task-smoke")]
    fn x86_64_isr_pic10();
    #[cfg(feature = "task-smoke")]
    fn x86_64_isr_pic11();
    #[cfg(feature = "task-smoke")]
    fn x86_64_isr_pic12();
    #[cfg(feature = "task-smoke")]
    fn x86_64_isr_pic13();
    #[cfg(feature = "task-smoke")]
    fn x86_64_isr_pic14();
    #[cfg(feature = "task-smoke")]
    fn x86_64_isr_pic15();
    fn x86_64_enter_user(root: u64, entry: u64, stack_top: u64);
    #[cfg(feature = "sched-smoke")]
    fn x86_64_load_ap_gdt(pointer: *const TablePointer);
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

#[repr(C)]
pub struct InterruptFrame {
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

fn tss_base(cpu: usize) -> *mut u8 {
    // SAFETY: the static array has MAX_CPUS entries; callers pass a CPU index.
    unsafe {
        let base = core::ptr::addr_of_mut!(TSS) as *mut Tss;
        base.add(cpu) as *mut u8
    }
}

fn write_tss_u64(cpu: usize, offset: usize, value: u64) {
    // SAFETY: TSS is a static 104-byte table per CPU; the caller uses
    // architectural offsets within it. Unaligned writes are required by the
    // TSS layout.
    unsafe {
        (tss_base(cpu).add(offset) as *mut u64).write_unaligned(value);
    }
}

fn write_tss_u16(cpu: usize, offset: usize, value: u16) {
    // SAFETY: same TSS-offset contract as write_tss_u64.
    unsafe {
        (tss_base(cpu).add(offset) as *mut u16).write_unaligned(value);
    }
}

fn stack_top(stack: *mut Stack) -> u64 {
    stack as usize as u64 + STACK_SIZE as u64
}

/// Program the ring-3-to-ring-0 stack for the thread being activated.
#[cfg(feature = "task-smoke")]
pub(crate) fn set_tss_rsp0(cpu: usize, stack_top: u64) {
    write_tss_u64(cpu, TSS_RSP0_OFFSET, stack_top);
}

/// Build the initial ring-3 trap frame at the top of a new kernel stack. The
/// TSS RSP0 is programmed separately when the scheduler activates the thread.
#[cfg(feature = "task-smoke")]
pub(crate) fn build_user_context(
    kernel_stack_top: u64,
    user_entry: u64,
    user_stack: u64,
) -> Option<usize> {
    let size = core::mem::size_of::<InterruptFrame>() as u64;
    if size != 176 || kernel_stack_top < size || kernel_stack_top & 0xf != 0 {
        return None;
    }
    let context = kernel_stack_top - size;
    let frame = InterruptFrame {
        r15: 0,
        r14: 0,
        r13: 0,
        r12: 0,
        r11: 0,
        r10: 0,
        r9: 0,
        r8: 0,
        rdi: 0,
        rsi: 0,
        rbp: 0,
        rbx: 0,
        rdx: 0,
        rcx: 0,
        rax: 0,
        vector: 0,
        error: 0,
        rip: user_entry,
        cs: 0x23,
        rflags: 0x202,
        rsp: user_stack,
        ss: 0x1b,
    };
    // SAFETY: the kernel stack was just allocated; the top frame area is unused
    // and the layout matches the common ISR restore path.
    unsafe {
        (context as *mut InterruptFrame).write(frame);
    }
    Some(context as usize)
}

fn tss_descriptor(base: u64, limit: u64) -> (u64, u64) {
    let low = (limit & 0xffff)
        | ((base & 0x00ff_ffff) << 16)
        | (0x89u64 << 40)
        | (((limit >> 16) & 0xf) << 48)
        | (((base >> 24) & 0xff) << 56);
    (low, base >> 32)
}

/// Load the already-initialized kernel GDT on a secondary CPU and reload the
/// 64-bit code selector.
#[cfg(feature = "sched-smoke")]
pub(crate) fn load_shared_gdt() {
    let gdt_pointer = TablePointer {
        limit: (GDT_ENTRIES * 8 - 1) as u16,
        base: unsafe { core::ptr::addr_of!(GDT) } as usize as u64,
    };
    // SAFETY: the boot CPU initialized GDT; the helper performs LGDT and a far
    // return to reload CS with selector 0x08 before returning.
    unsafe {
        x86_64_load_ap_gdt(&gdt_pointer);
    }
}

/// Load this CPU's per-AP TSS selector into TR.
#[cfg(feature = "sched-smoke")]
pub(crate) fn load_shared_tss(cpu: usize) {
    let selector = TSS_SELECTOR + (cpu as u16) * 0x10;
    // SAFETY: the shared GDT contains MAX_CPUS TSS descriptors and the AP has
    // already loaded it; the selector is private to this CPU.
    unsafe {
        asm!(
            "ltr {0:x}",
            in(reg) selector,
            options(nostack, preserves_flags),
        );
    }
}

/// Load the already-initialized kernel IDT on a secondary CPU.
#[cfg(feature = "sched-smoke")]
pub(crate) fn load_shared_idt() {
    let idt_pointer = TablePointer {
        limit: (256 * 16 - 1) as u16,
        base: unsafe { core::ptr::addr_of!(IDT) } as usize as u64,
    };
    // SAFETY: the boot CPU initialized IDT before SIPI; the table is mapped in
    // the kernel root and shared by all CPUs.
    unsafe {
        asm!("lidt [{}]", in(reg) &idt_pointer, options(nostack));
    }
}

pub(crate) fn init_gdt_tss() {
    if GDT_INITIALIZED.swap(true, Ordering::AcqRel) {
        return;
    }
    // SAFETY: these are addresses of private boot statics; no references with
    // aliasing obligations are created, and the boot path is single-threaded.
    let (kernel_stack, gdt_base) = unsafe {
        (
            core::ptr::addr_of_mut!(KERNEL_ENTRY_STACK),
            core::ptr::addr_of!(GDT) as usize as u64,
        )
    };
    for cpu in 0..capax_abi::MAX_CPUS {
        let rsp0 = if cpu == 0 { stack_top(kernel_stack) } else { 0 };
        write_tss_u64(cpu, TSS_RSP0_OFFSET, rsp0);
        // SAFETY: the array has MAX_CPUS entries and the loop is bounded.
        let double_fault =
            unsafe { (core::ptr::addr_of_mut!(DOUBLE_FAULT_STACKS) as *mut Stack).add(cpu) };
        write_tss_u64(cpu, TSS_IST1_OFFSET, stack_top(double_fault));
        write_tss_u16(cpu, TSS_IOMAP_BASE_OFFSET, TSS_SIZE as u16);
        // SAFETY: the array has MAX_CPUS entries and the loop is bounded.
        let base = unsafe { (core::ptr::addr_of!(TSS) as *const Tss).add(cpu) } as usize as u64;
        let (tss_low, tss_high) = tss_descriptor(base, (TSS_SIZE - 1) as u64);
        // SAFETY: private GDT used by the interrupt-disabled boot path.
        unsafe {
            GDT[5 + cpu * 2] = tss_low;
            GDT[5 + cpu * 2 + 1] = tss_high;
        }
    }

    // SAFETY: the GDT is a private static table loaded only by this
    // feature-gated boot path; the CPU is single-threaded and interrupts are
    // disabled. The descriptors preserve the existing kernel code/data slots.
    unsafe {
        GDT[0] = 0;
        GDT[1] = 0x00AF_9A00_0000_FFFF; // kernel code, DPL0
        GDT[2] = 0x00CF_9200_0000_FFFF; // kernel data, DPL0
        GDT[3] = 0x00CF_F200_0000_FFFF; // user data, DPL3
        GDT[4] = 0x00AF_FA00_0000_FFFF; // user code, DPL3
    }

    let gdt_pointer = TablePointer {
        limit: (GDT_ENTRIES * 8 - 1) as u16,
        base: gdt_base,
    };
    // SAFETY: loads the new GDT from a valid static table. The current
    // kernel code/data selectors (0x08/0x10) retain the same descriptors.
    unsafe {
        asm!("lgdt [{}]", in(reg) &gdt_pointer, options(nostack));
        asm!(
            "ltr {0:x}",
            in(reg) TSS_SELECTOR,
            options(nostack, preserves_flags),
        );
    }
}

pub(crate) fn init_idt() {
    if IDT_INITIALIZED.swap(true, Ordering::AcqRel) {
        return;
    }
    let isr_table = unsafe { &x86_64_isr_table };
    let unhandled = x86_64_isr_unhandled as usize as u64;
    let isr80 = x86_64_isr_80 as usize as u64;
    // SAFETY: address of a private boot static; no reference is created.
    let idt_base = unsafe { core::ptr::addr_of!(IDT) } as usize as u64;

    // SAFETY: the IDT is a private static table initialized before it is
    // loaded; vector 8 uses the dedicated IST1 double-fault stack.
    unsafe {
        let mut vector = 0usize;
        while vector < 256 {
            IDT[vector] = IdtEntry::new(unhandled, KERNEL_CODE_SELECTOR, 0, 0);
            vector += 1;
        }
        vector = 0;
        while vector < 32 {
            let ist = if vector == 8 { 1 } else { 0 };
            IDT[vector] = IdtEntry::new(isr_table[vector], KERNEL_CODE_SELECTOR, ist, 0);
            vector += 1;
        }
        IDT[0x80] = IdtEntry::new(isr80, KERNEL_CODE_SELECTOR, 0, 3);
        #[cfg(feature = "sched-smoke")]
        {
            IDT[0x20] = IdtEntry::new(x86_64_isr_timer as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
            IDT[0x21] = IdtEntry::new(x86_64_isr_ipi as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
        }
        #[cfg(feature = "task-smoke")]
        {
            IDT[0x28] = IdtEntry::new(x86_64_isr_pic8 as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
            IDT[0x29] = IdtEntry::new(x86_64_isr_pic9 as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
            IDT[0x2a] = IdtEntry::new(x86_64_isr_pic10 as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
            IDT[0x2b] = IdtEntry::new(x86_64_isr_pic11 as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
            IDT[0x2c] = IdtEntry::new(x86_64_isr_pic12 as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
            IDT[0x2d] = IdtEntry::new(x86_64_isr_pic13 as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
            IDT[0x2e] = IdtEntry::new(x86_64_isr_pic14 as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
            IDT[0x2f] = IdtEntry::new(x86_64_isr_pic15 as usize as u64, KERNEL_CODE_SELECTOR, 0, 0);
        }
    }

    let idt_pointer = TablePointer {
        limit: (256 * 16 - 1) as u16,
        base: idt_base,
    };
    // SAFETY: loads the initialized IDT; interrupts remain disabled and the
    // user test uses only synchronous exceptions and int 0x80.
    unsafe {
        asm!("lidt [{}]", in(reg) &idt_pointer, options(nostack));
    }
}

fn read_cr2() -> u64 {
    let value: u64;
    // SAFETY: CR2 holds the last page-fault linear address and is readable in
    // ring 0; this function is only used in the exception path.
    unsafe {
        asm!(
            "mov {0}, cr2",
            out(reg) value,
            options(nomem, nostack, preserves_flags),
        );
    }
    value
}

fn report_user_exception(frame: &InterruptFrame) {
    if frame.vector == 14 {
        let cr2 = read_cr2();
        crate::console::print(format_args!(
            "capax: user exception vector=14 error={:#x} rip={:#x} cr2={:#x}\n",
            frame.error, frame.rip, cr2,
        ));
        if cr2 == USER_STACK_TOP_64 {
            crate::console::print(format_args!("capax: user guard-page fault\n"));
        }
        #[cfg(feature = "task-tlb-smoke")]
        if crate::tlb_test::fault_in_target(cr2 as usize) {
            crate::console::print(format_args!("capax: tlb fault observed\n"));
        }
        if frame.error & 0x3 == 0x3 {
            crate::console::print(format_args!("capax: user write-protection fault\n"));
        }
        crate::console::print(format_args!("capax: user fault handled\n"));
    } else {
        crate::console::print(format_args!(
            "capax: user exception vector={} error={:#x} rip={:#x}\n",
            frame.vector, frame.error, frame.rip,
        ));
    }
}

fn syscall_write(frame: &mut InterruptFrame) {
    let fd = frame.rdi;
    let pointer = frame.rsi;
    let length = frame.rdx;
    if fd != 1 || length > 512 {
        frame.rax = SYSCALL_ERROR;
        return;
    }
    let mut buffer = [0u8; 512];
    let bytes = &mut buffer[..length as usize];
    if !mmu::copy_from_user_current(pointer, bytes) {
        frame.rax = SYSCALL_ERROR;
        return;
    }
    crate::console::write_bytes(bytes);
    frame.rax = length;
}

/// Replace the current image with a named initrd image while keeping the
/// process, capability table, thread, and kernel stack. The new address space
/// becomes active before the old private tree is released.
#[cfg(feature = "task-smoke")]
fn x86_64_exec(frame: &mut InterruptFrame) -> *mut InterruptFrame {
    let length = frame.rsi as usize;
    if length == 0 || length > 16 {
        frame.rax = capax_abi::Error::InvalidArgument.as_wire() as u64;
        return frame as *mut InterruptFrame;
    }
    let mut name = [0u8; 16];
    if !mmu::copy_from_user_current(frame.rdi, &mut name[..length]) {
        frame.rax = capax_abi::Error::InvalidAddress.as_wire() as u64;
        return frame as *mut InterruptFrame;
    }
    let (root, entry) = match crate::process::load_named_image(&name[..length]) {
        Ok(image) => image,
        Err(error) => {
            frame.rax = error.as_wire() as u64;
            return frame as *mut InterruptFrame;
        }
    };
    let old_root = match crate::sched::current_address_space() {
        Some(root) => root,
        None => {
            crate::arch::destroy_user_address_space(root);
            frame.rax = capax_abi::Error::Internal.as_wire() as u64;
            return frame as *mut InterruptFrame;
        }
    };
    if !crate::sched::set_current_address_space(root) {
        crate::arch::destroy_user_address_space(root);
        frame.rax = capax_abi::Error::Internal.as_wire() as u64;
        return frame as *mut InterruptFrame;
    }
    frame.r15 = 0;
    frame.r14 = 0;
    frame.r13 = 0;
    frame.r12 = 0;
    frame.r11 = 0;
    frame.r10 = 0;
    frame.r9 = 0;
    frame.r8 = 0;
    frame.rdi = 0;
    frame.rsi = 0;
    frame.rbp = 0;
    frame.rbx = 0;
    frame.rdx = 0;
    frame.rcx = 0;
    frame.rax = 0;
    frame.vector = 0;
    frame.error = 0;
    frame.rip = entry;
    frame.cs = 0x23;
    frame.rflags = 0x202;
    frame.rsp = USER_STACK_TOP_64;
    frame.ss = 0x1b;
    mmu::switch_root(root as u64);
    if let Some(process) = crate::sched::current_process() {
        crate::process::detach_mapped_buffers(process);
    }
    if old_root != 0 {
        crate::arch::destroy_user_address_space(old_root);
    }
    frame as *mut InterruptFrame
}

fn syscall_dispatch(frame: &mut InterruptFrame) -> *mut InterruptFrame {
    if frame.rax as u32 == SYSCALL_EXEC {
        #[cfg(feature = "task-smoke")]
        {
            return x86_64_exec(frame);
        }
        #[cfg(not(feature = "task-smoke"))]
        {
            frame.rax = SYSCALL_ERROR;
            return frame as *mut InterruptFrame;
        }
    }
    match frame.rax as u32 {
        SYSCALL_WRITE => syscall_write(frame),
        _ => {
            #[cfg(feature = "task-smoke")]
            {
                let args = [
                    frame.rdi as usize,
                    frame.rsi as usize,
                    frame.rdx as usize,
                    frame.r10 as usize,
                    frame.r8 as usize,
                    frame.r9 as usize,
                ];
                if let Some(result) = crate::syscall::try_dispatch(frame.rax as u32, args) {
                    if result == crate::syscall::SYSCALL_BLOCKED {
                        frame.rax = capax_abi::Error::WouldBlock.as_wire() as u64;
                        return crate::sched::block_current(frame as *mut InterruptFrame as usize)
                            as *mut InterruptFrame;
                    }
                    frame.rax = result as u64;
                    return frame as *mut InterruptFrame;
                }
            }
            frame.rax = SYSCALL_ERROR;
        }
    }
    frame as *mut InterruptFrame
}

/// Rust side of the common x86_64 interrupt stub. The stub saves a full
/// register frame, calls this function, and resumes the frame pointer returned
/// here. Without the scheduler this is always the same frame; with the timer
/// scheduler it can be another thread's saved frame.
#[no_mangle]
pub extern "C" fn x86_64_interrupt_dispatch(frame: *mut InterruptFrame) -> *mut InterruptFrame {
    // SAFETY: the assembly stub passes a pointer to the register frame it
    // just pushed; the frame is valid for the duration of this callback.
    let selected = unsafe { &mut *frame };
    #[cfg(feature = "sched-smoke")]
    if selected.vector == 0x20 {
        let boot = crate::percpu::boot_index();
        let current = crate::percpu::current_index();
        if current == Some(boot) {
            super::sched::timer_ack();
        } else {
            super::apic::eoi();
            if let Some(index) = current {
                let ticks = crate::percpu::note_timer_tick(index);
                if ticks == 3 {
                    crate::console::print(format_args!("capax: cpu {} timer ok\n", index));
                    let _ = crate::percpu::mark_timer_ok(index);
                }
            }
        }
        return crate::sched::on_timer(frame as usize) as *mut InterruptFrame;
    }
    #[cfg(feature = "sched-smoke")]
    if selected.vector == 0x21 {
        super::apic::eoi();
        return crate::smp::handle_ipi(frame as usize) as *mut InterruptFrame;
    }
    #[cfg(feature = "task-smoke")]
    if (0x28..=0x2f).contains(&selected.vector) {
        let irq = (selected.vector - 0x20) as u32;
        crate::device_irq::handle_irq_line(irq);
        super::sched::pic_eoi(irq);
        super::apic::eoi();
        return frame;
    }
    if selected.vector == 0x80 {
        if selected.rax as u32 == SYSCALL_EXIT {
            let code = selected.rdi;
            #[cfg(feature = "task-smoke")]
            {
                crate::console::print(format_args!("capax: task exit code={}\n", code));
                return crate::sched::terminate_current_with_status(frame as usize, code as u32)
                    as *mut InterruptFrame;
            }
            #[cfg(not(feature = "task-smoke"))]
            {
                crate::console::print(format_args!("capax: user exit code={}\n", code));
                crate::arch::halt_forever()
            }
        }
        return syscall_dispatch(selected);
    }
    if selected.cs & 3 == 3 {
        report_user_exception(selected);
        #[cfg(feature = "task-smoke")]
        {
            crate::console::print(format_args!("capax: task fault terminated\n"));
            return crate::sched::terminate_current_with_status(frame as usize, 139)
                as *mut InterruptFrame;
        }
        #[cfg(not(feature = "task-smoke"))]
        {
            crate::arch::halt_forever()
        }
    }
    crate::console::print(format_args!(
        "capax: kernel exception vector={} error={:#x} rip={:#x}\n",
        selected.vector, selected.error, selected.rip,
    ));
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
    // SAFETY: the code frame is zeroed and kernel-identity mapped before the
    // user root is activated; source and destination do not overlap.
    unsafe {
        core::ptr::copy_nonoverlapping(start as *const u8, code_frame as usize as *mut u8, length);
    }
    if !aspace.map_page(USER_CODE_64, code_frame, false, true) {
        return false;
    }
    if !aspace.map_page(USER_STACK_TOP_64 - USER_PAGE_SIZE, stack_frame, true, false) {
        return false;
    }
    // Guard pages must be absent from the address space, not merely RO.
    if aspace.page_present(USER_SPACE_BASE_64)
        || aspace.page_present(USER_SPACE_END_64 - USER_PAGE_SIZE)
    {
        return false;
    }
    true
}

/// Create the user address space and enter ring 3. If the user test returns
/// unexpectedly, halt rather than running a kernel path with user state.
pub fn run() {
    let aspace = match build_user_address_space() {
        Some(aspace) => aspace,
        None => panic!("x86_64: failed to create user address space"),
    };
    crate::console::print(format_args!("capax: user guards=ok\n"));
    init_gdt_tss();
    init_idt();

    crate::console::print(format_args!("capax: entering user mode\n"));
    // SAFETY: GDT/TSS/IDT and the user root are ready; the user stack is
    // mapped, and the kernel is mapped supervisor-only in that root.
    unsafe {
        x86_64_enter_user(aspace.root(), USER_CODE_64, USER_STACK_TOP_64);
    }
    crate::arch::halt_forever()
}

/// M2.5 feature-gated user-task smoke: one scheduled ring-3 task plus idle.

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
        USER_CODE_64 as u64,
        USER_STACK_TOP_64 as u64,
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
    let aspace = build_user_address_space().expect("x86_64: failed to build user task image");
    crate::arch::sched_prepare();
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("x86_64: failed to create task idle thread");
    }
    if crate::sched::create_user_thread(1, aspace.root() as usize, USER_CODE_64, USER_STACK_TOP_64)
        .is_none()
    {
        panic!("x86_64: failed to create user task");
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
    let image = parse_elf64(bytes, USER_SPACE_BASE_64, USER_SPACE_END_64, 62).ok()?;
    let aspace = load_init_address_space(bytes, &image)?;
    Some((aspace.root() as usize, image.entry()))
}

#[cfg(feature = "init-smoke")]
pub fn run_init_smoke() -> ! {
    let bytes = crate::initrd::find(b"init").unwrap_or_else(|| {
        crate::console::print(format_args!("capax: init image missing from initrd\n"));
        panic!("x86_64: init image missing");
    });
    let (root, entry) = load_user_image(bytes).unwrap_or_else(|| {
        crate::console::print(format_args!("capax: init ELF invalid\n"));
        panic!("x86_64: invalid init ELF");
    });
    crate::arch::sched_prepare();
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("x86_64: failed to create init idle thread");
    }
    let process = match crate::process::create_process() {
        Some(process) => process,
        None => panic!("x86_64: failed to create init process"),
    };
    let directory = match crate::process::create_device_directory(process) {
        Ok(handle) => handle,
        Err(_) => panic!("x86_64: failed to create init device directory"),
    };
    if directory.raw() != capax_abi::BOOTSTRAP_CAP0 {
        panic!("x86_64: init device directory is not bootstrap cap0");
    }
    if crate::sched::create_user_thread_for_process(1, process, root, entry, USER_STACK_TOP_64)
        .is_none()
    {
        panic!("x86_64: failed to create init thread");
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
