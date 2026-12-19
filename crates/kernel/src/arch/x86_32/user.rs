//! x86_32 user-mode smoke path (M2.3, feature-gated).
//!
//! Mirrors the x86_64 bring-up slice: one private PAE address space, a copied
//! test payload and guarded stack, a GDT/TSS/IDT, entry to ring 3, and the
//! initial write/exit syscalls through `int 0x80`. It is not the final process
//! or scheduler model.

use core::arch::asm;
use core::sync::atomic::{AtomicBool, Ordering};

use capax_abi::{
    SYSCALL_ERROR, SYSCALL_EXIT, SYSCALL_WRITE, USER_CODE_32, USER_PAGE_SIZE, USER_SPACE_BASE_32,
    USER_SPACE_END_32, USER_STACK_TOP_32,
};

use super::mmu;

core::arch::global_asm!(include_str!("user.S"));

const KERNEL_CODE_SELECTOR: u16 = 0x08;
const KERNEL_DATA_SELECTOR: u16 = 0x10;
const GDT_ENTRIES: usize = 9;
const TSS_SELECTOR: u16 = 0x28;
const TSS_SIZE: usize = 104;
const TSS_ESP0_OFFSET: usize = 4;
const TSS_SS0_OFFSET: usize = 8;
const TSS_IOMAP_BASE_OFFSET: usize = 102;

const STACK_SIZE: usize = 16 * 1024;

#[repr(C, packed)]
struct TablePointer {
    limit: u16,
    base: u32,
}

#[repr(C, align(8))]
struct IdtEntry {
    offset_low: u16,
    selector: u16,
    zero: u8,
    type_attr: u8,
    offset_high: u16,
}

impl IdtEntry {
    const EMPTY: IdtEntry = IdtEntry {
        offset_low: 0,
        selector: 0,
        zero: 0,
        type_attr: 0,
        offset_high: 0,
    };

    fn new(handler: u32, selector: u16, dpl: u8) -> IdtEntry {
        IdtEntry {
            offset_low: handler as u16,
            selector,
            zero: 0,
            type_attr: 0x8e | ((dpl & 0x3) << 5),
            offset_high: (handler >> 16) as u16,
        }
    }
}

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

extern "C" {
    static x86_32_isr_table: [u32; 32];
    fn x86_32_isr_80();
    #[cfg(feature = "sched-smoke")]
    fn x86_32_isr_timer();
    #[cfg(feature = "sched-smoke")]
    fn x86_32_isr_ipi();
    fn x86_32_isr_unhandled();
    fn x86_32_enter_user(root: u32, entry: u32, stack_top: u32);
    fn x86_32_load_gdt(pointer: *const TablePointer);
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
    user_esp: u32,
    user_ss: u32,
}

fn tss_base(cpu: usize) -> *mut u8 {
    // SAFETY: the static array has MAX_CPUS entries; callers pass a CPU index.
    unsafe {
        let base = core::ptr::addr_of_mut!(TSS) as *mut Tss;
        base.add(cpu) as *mut u8
    }
}

fn write_tss_u32(cpu: usize, offset: usize, value: u32) {
    // SAFETY: TSS is a static 104-byte table per CPU and the offsets are fixed
    // by the 32-bit TSS layout. Writes are unaligned by design.
    unsafe {
        (tss_base(cpu).add(offset) as *mut u32).write_unaligned(value);
    }
}

fn write_tss_u16(cpu: usize, offset: usize, value: u16) {
    // SAFETY: same fixed TSS layout as write_tss_u32.
    unsafe {
        (tss_base(cpu).add(offset) as *mut u16).write_unaligned(value);
    }
}

fn stack_top(stack: *mut Stack) -> u32 {
    stack as usize as u32 + STACK_SIZE as u32
}

/// Program the ring-3-to-ring-0 stack for the thread being activated.
#[cfg(feature = "task-smoke")]
pub(crate) fn set_tss_esp0(cpu: usize, stack_top: u32) {
    write_tss_u32(cpu, TSS_ESP0_OFFSET, stack_top);
}

/// Build the initial ring-3 trap frame at the top of a new kernel stack.
#[cfg(feature = "task-smoke")]
pub(crate) fn build_user_context(
    kernel_stack_top: u32,
    user_entry: u32,
    user_stack: u32,
) -> Option<usize> {
    let size = core::mem::size_of::<InterruptFrame>() as u32;
    if size != 56 || kernel_stack_top < size || kernel_stack_top & 0xf != 0 {
        return None;
    }
    let context = kernel_stack_top - size;
    let frame = InterruptFrame {
        edi: 0,
        esi: 0,
        ebp: 0,
        ebx: 0,
        edx: 0,
        ecx: 0,
        eax: 0,
        vector: 0,
        error: 0,
        eip: user_entry,
        cs: 0x23,
        eflags: 0x202,
        user_esp: user_stack,
        user_ss: 0x1b,
    };
    // SAFETY: the kernel stack was just allocated; the top frame area is unused
    // and matches the common ISR restore path.
    unsafe {
        (context as *mut InterruptFrame).write(frame);
    }
    Some(context as usize)
}

fn tss_descriptor(base: u32, limit: u32) -> u64 {
    let low = (limit as u64 & 0xffff)
        | ((base as u64 & 0x00ff_ffff) << 16)
        | (0x89u64 << 40)
        | (((limit as u64 >> 16) & 0xf) << 48)
        | (((base as u64 >> 24) & 0xff) << 56);
    low
}

/// Load the already-initialized kernel GDT on a secondary CPU.
#[cfg(feature = "sched-smoke")]
pub(crate) fn load_shared_gdt() {
    let gdt_pointer = TablePointer {
        limit: (GDT_ENTRIES * 8 - 1) as u16,
        base: unsafe { core::ptr::addr_of!(GDT) } as usize as u32,
    };
    // SAFETY: the BSP initialized GDT before SIPI; the helper also reloads CS
    // and the flat data segments.
    unsafe {
        x86_32_load_gdt(&gdt_pointer);
    }
}

/// Load this CPU's per-AP TSS selector into TR.
#[cfg(feature = "sched-smoke")]
pub(crate) fn load_shared_tss(cpu: usize) {
    let selector = TSS_SELECTOR + (cpu as u16) * 8;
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
        limit: (256 * 8 - 1) as u16,
        base: unsafe { core::ptr::addr_of!(IDT) } as usize as u32,
    };
    // SAFETY: the BSP initialized IDT before SIPI; it is mapped in the kernel
    // root and shared by all CPUs.
    unsafe {
        asm!("lidt [{}]", in(reg) &idt_pointer, options(nostack));
    }
}

pub(crate) fn init_gdt_tss() {
    if GDT_INITIALIZED.swap(true, Ordering::AcqRel) {
        return;
    }
    // SAFETY: addresses of private boot statics; no references are created.
    let (kernel_stack, gdt_base) = unsafe {
        (
            core::ptr::addr_of_mut!(KERNEL_ENTRY_STACK),
            core::ptr::addr_of!(GDT) as usize as u32,
        )
    };
    for cpu in 0..capax_abi::MAX_CPUS {
        let esp0 = if cpu == 0 { stack_top(kernel_stack) } else { 0 };
        write_tss_u32(cpu, TSS_ESP0_OFFSET, esp0);
        write_tss_u16(cpu, TSS_SS0_OFFSET, KERNEL_DATA_SELECTOR);
        write_tss_u16(cpu, TSS_IOMAP_BASE_OFFSET, TSS_SIZE as u16);
        // SAFETY: the array has MAX_CPUS entries and the loop is bounded.
        let base = unsafe { (core::ptr::addr_of!(TSS) as *const Tss).add(cpu) } as usize as u32;
        let tss = tss_descriptor(base, (TSS_SIZE - 1) as u32);
        // SAFETY: private GDT used by the interrupt-disabled boot path.
        unsafe {
            GDT[5 + cpu] = tss;
        }
    }
    // SAFETY: private GDT/TSS used by the single-threaded, interrupt-disabled
    // feature-gated boot path.
    unsafe {
        GDT[0] = 0;
        GDT[1] = 0x00CF_9A00_0000_FFFF; // kernel code, DPL0, 32-bit flat
        GDT[2] = 0x00CF_9200_0000_FFFF; // kernel data, DPL0, 32-bit flat
        GDT[3] = 0x00CF_F200_0000_FFFF; // user data, DPL3, 32-bit flat
        GDT[4] = 0x00CF_FA00_0000_FFFF; // user code, DPL3, 32-bit flat
    }
    let gdt_pointer = TablePointer {
        limit: (GDT_ENTRIES * 8 - 1) as u16,
        base: gdt_base,
    };
    // SAFETY: loads the new GDT and far-jumps to the same flat kernel code
    // segment; the current code and stack remain identity mapped.
    unsafe {
        x86_32_load_gdt(&gdt_pointer);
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
    let isr_table = unsafe { &x86_32_isr_table };
    let unhandled = x86_32_isr_unhandled as usize as u32;
    let isr80 = x86_32_isr_80 as usize as u32;
    // SAFETY: address of a private boot static; no reference is created.
    let idt_base = unsafe { core::ptr::addr_of!(IDT) } as usize as u32;

    // SAFETY: IDT is a private static table initialized before it is loaded.
    unsafe {
        let mut vector = 0usize;
        while vector < 256 {
            IDT[vector] = IdtEntry::new(unhandled, KERNEL_CODE_SELECTOR, 0);
            vector += 1;
        }
        vector = 0;
        while vector < 32 {
            IDT[vector] = IdtEntry::new(isr_table[vector], KERNEL_CODE_SELECTOR, 0);
            vector += 1;
        }
        IDT[0x80] = IdtEntry::new(isr80, KERNEL_CODE_SELECTOR, 3);
        #[cfg(feature = "sched-smoke")]
        {
            IDT[0x20] = IdtEntry::new(x86_32_isr_timer as usize as u32, KERNEL_CODE_SELECTOR, 0);
            IDT[0x21] = IdtEntry::new(x86_32_isr_ipi as usize as u32, KERNEL_CODE_SELECTOR, 0);
        }
    }

    let idt_pointer = TablePointer {
        limit: (256 * 8 - 1) as u16,
        base: idt_base,
    };
    // SAFETY: loads the initialized IDT; interrupts remain disabled.
    unsafe {
        asm!("lidt [{}]", in(reg) &idt_pointer, options(nostack));
    }
}

fn read_cr2() -> u32 {
    let value: u32;
    // SAFETY: CR2 is readable in ring 0 and holds the last page-fault address.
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
            "capax: user exception vector=14 error={:#x} eip={:#x} cr2={:#x}\n",
            frame.error, frame.eip, cr2,
        ));
        if cr2 == USER_STACK_TOP_32 as u32 {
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
            "capax: user exception vector={} error={:#x} eip={:#x}\n",
            frame.vector, frame.error, frame.eip,
        ));
    }
}

fn syscall_write(frame: &mut InterruptFrame) {
    let fd = frame.ebx;
    let pointer = frame.ecx as u64;
    let length = frame.edx;
    if fd != 1 || length > 512 {
        frame.eax = SYSCALL_ERROR as u32;
        return;
    }
    let mut buffer = [0u8; 512];
    let bytes = &mut buffer[..length as usize];
    if !mmu::copy_from_user_current(pointer, bytes) {
        frame.eax = SYSCALL_ERROR as u32;
        return;
    }
    crate::console::write_bytes(bytes);
    frame.eax = length;
}

fn syscall_dispatch(frame: &mut InterruptFrame) -> *mut InterruptFrame {
    match frame.eax {
        SYSCALL_WRITE => syscall_write(frame),
        other => {
            #[cfg(feature = "task-smoke")]
            {
                let args = [
                    frame.ebx as usize,
                    frame.ecx as usize,
                    frame.edx as usize,
                    frame.esi as usize,
                    frame.edi as usize,
                    frame.ebp as usize,
                ];
                if let Some(result) = crate::syscall::try_dispatch(other, args) {
                    if result == crate::syscall::SYSCALL_BLOCKED {
                        frame.eax = capax_abi::Error::WouldBlock.as_wire() as u32;
                        return crate::sched::block_current(frame as *mut InterruptFrame as usize)
                            as *mut InterruptFrame;
                    }
                    frame.eax = result as u32;
                    return frame as *mut InterruptFrame;
                }
            }
            let _ = other;
            frame.eax = SYSCALL_ERROR as u32;
        }
    }
    frame as *mut InterruptFrame
}

/// Rust side of the common x86_32 interrupt stub. Returns the trap-frame
/// pointer whose register image must be resumed.
#[no_mangle]
pub extern "C" fn x86_32_interrupt_dispatch(frame: *mut InterruptFrame) -> *mut InterruptFrame {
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
    if selected.vector == 0x80 {
        if selected.eax == SYSCALL_EXIT {
            let code = selected.ebx;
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
        "capax: kernel exception vector={} error={:#x} eip={:#x}\n",
        selected.vector, selected.error, selected.eip,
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

/// Create the user address space and enter ring 3. Halt if the test ever
/// returns to this function.
pub fn run() {
    let aspace = match build_user_address_space() {
        Some(aspace) => aspace,
        None => panic!("x86_32: failed to create user address space"),
    };
    crate::console::print(format_args!("capax: user guards=ok\n"));
    init_gdt_tss();
    init_idt();

    crate::console::print(format_args!("capax: entering user mode\n"));
    // SAFETY: GDT/TSS/IDT and the user root are ready, the stack is mapped, and
    // kernel mappings in that root are supervisor-only.
    unsafe {
        x86_32_enter_user(
            aspace.root() as u32,
            USER_CODE_32 as u32,
            USER_STACK_TOP_32 as u32,
        );
    }
    crate::arch::halt_forever()
}

/// M2.5 feature-gated user-task termination smoke for x86_32.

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
    let aspace = build_user_address_space().expect("x86_32: failed to build user task image");
    crate::arch::sched_prepare();
    if crate::sched::create_task_idle_thread().is_none() {
        panic!("x86_32: failed to create task idle thread");
    }
    if crate::sched::create_user_thread(
        1,
        aspace.root() as usize,
        USER_CODE_32 as u64,
        USER_STACK_TOP_32 as u64,
    )
    .is_none()
    {
        panic!("x86_32: failed to create user task");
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
