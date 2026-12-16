//! x86_32 user-mode smoke path (M2.3, feature-gated).
//!
//! Mirrors the x86_64 bring-up slice: one private PAE address space, a copied
//! test payload and guarded stack, a GDT/TSS/IDT, entry to ring 3, and the
//! initial write/exit syscalls through `int 0x80`. It is not the final process
//! or scheduler model.

use core::arch::asm;

use funos_abi::{
    SYSCALL_ERROR, SYSCALL_EXIT, SYSCALL_WRITE, USER_CODE_32, USER_PAGE_SIZE, USER_SPACE_BASE_32,
    USER_SPACE_END_32, USER_STACK_TOP_32,
};

use super::mmu;

core::arch::global_asm!(include_str!("user.S"));

const KERNEL_CODE_SELECTOR: u16 = 0x08;
const KERNEL_DATA_SELECTOR: u16 = 0x10;
const GDT_ENTRIES: usize = 6;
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
struct Stack([u8; STACK_SIZE]);

#[repr(align(16))]
struct Tss([u8; TSS_SIZE]);

static mut GDT: [u64; GDT_ENTRIES] = [0; GDT_ENTRIES];
static mut IDT: [IdtEntry; 256] = [IdtEntry::EMPTY; 256];
static mut TSS: Tss = Tss([0; TSS_SIZE]);
static mut KERNEL_ENTRY_STACK: Stack = Stack([0; STACK_SIZE]);

extern "C" {
    static x86_32_isr_table: [u32; 32];
    fn x86_32_isr_80();
    #[cfg(feature = "sched-smoke")]
    fn x86_32_isr_timer();
    fn x86_32_isr_unhandled();
    fn x86_32_enter_user(root: u32, entry: u32, stack_top: u32);
    fn x86_32_load_gdt(pointer: *const TablePointer);
    #[cfg(not(feature = "user-fault-smoke"))]
    static funos_user_smoke_start: u8;
    #[cfg(not(feature = "user-fault-smoke"))]
    static funos_user_smoke_end: u8;
    #[cfg(feature = "user-fault-smoke")]
    static funos_user_fault_start: u8;
    #[cfg(feature = "user-fault-smoke")]
    static funos_user_fault_end: u8;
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

fn write_tss_u32(offset: usize, value: u32) {
    // SAFETY: TSS is a static 104-byte table and the offsets are fixed by the
    // 32-bit TSS layout. Writes are unaligned by design.
    unsafe {
        let base = core::ptr::addr_of_mut!(TSS) as *mut u8;
        (base.add(offset) as *mut u32).write_unaligned(value);
    }
}

fn write_tss_u16(offset: usize, value: u16) {
    // SAFETY: same fixed TSS layout as write_tss_u32.
    unsafe {
        let base = core::ptr::addr_of_mut!(TSS) as *mut u8;
        (base.add(offset) as *mut u16).write_unaligned(value);
    }
}

fn stack_top(stack: *mut Stack) -> u32 {
    stack as usize as u32 + STACK_SIZE as u32
}

fn tss_descriptor(base: u32, limit: u32) -> u64 {
    let low = (limit as u64 & 0xffff)
        | ((base as u64 & 0x00ff_ffff) << 16)
        | (0x89u64 << 40)
        | (((limit as u64 >> 16) & 0xf) << 48)
        | (((base as u64 >> 24) & 0xff) << 56);
    low
}

pub(crate) fn init_gdt_tss() {
    // SAFETY: addresses of private boot statics; no references are created.
    let (kernel_stack, tss_base, gdt_base) = unsafe {
        (
            core::ptr::addr_of_mut!(KERNEL_ENTRY_STACK),
            core::ptr::addr_of!(TSS) as usize as u32,
            core::ptr::addr_of!(GDT) as usize as u32,
        )
    };
    write_tss_u32(TSS_ESP0_OFFSET, stack_top(kernel_stack));
    write_tss_u16(TSS_SS0_OFFSET, KERNEL_DATA_SELECTOR);
    write_tss_u16(TSS_IOMAP_BASE_OFFSET, TSS_SIZE as u16);

    let tss = tss_descriptor(tss_base, (TSS_SIZE - 1) as u32);
    // SAFETY: private GDT/TSS used by the single-threaded, interrupt-disabled
    // feature-gated boot path.
    unsafe {
        GDT[0] = 0;
        GDT[1] = 0x00CF_9A00_0000_FFFF; // kernel code, DPL0, 32-bit flat
        GDT[2] = 0x00CF_9200_0000_FFFF; // kernel data, DPL0, 32-bit flat
        GDT[3] = 0x00CF_F200_0000_FFFF; // user data, DPL3, 32-bit flat
        GDT[4] = 0x00CF_FA00_0000_FFFF; // user code, DPL3, 32-bit flat
        GDT[5] = tss;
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

fn user_exception(frame: &InterruptFrame) -> ! {
    if frame.vector == 14 {
        crate::console::print(format_args!(
            "funos: user exception vector=14 error={:#x} eip={:#x} cr2={:#x}\n",
            frame.error,
            frame.eip,
            read_cr2(),
        ));
        if frame.error & 0x3 == 0x3 {
            crate::console::print(format_args!("funos: user write-protection fault\n"));
        }
        crate::console::print(format_args!("funos: user fault handled\n"));
    } else {
        crate::console::print(format_args!(
            "funos: user exception vector={} error={:#x} eip={:#x}\n",
            frame.vector, frame.error, frame.eip,
        ));
    }
    crate::arch::halt_forever()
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

fn syscall_dispatch(frame: &mut InterruptFrame) {
    match frame.eax {
        SYSCALL_WRITE => syscall_write(frame),
        SYSCALL_EXIT => {
            let code = frame.ebx;
            crate::console::print(format_args!("funos: user exit code={}\n", code));
            crate::arch::halt_forever();
        }
        _ => frame.eax = SYSCALL_ERROR as u32,
    }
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
        super::sched::timer_ack();
        return crate::sched::on_timer(frame as usize) as *mut InterruptFrame;
    }
    if selected.vector == 0x80 {
        syscall_dispatch(selected);
    } else if selected.cs & 3 == 3 {
        user_exception(selected);
    } else {
        crate::console::print(format_args!(
            "funos: kernel exception vector={} error={:#x} eip={:#x}\n",
            selected.vector, selected.error, selected.eip,
        ));
        crate::arch::halt_forever();
    }
    frame
}

#[cfg(not(feature = "user-fault-smoke"))]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled hello payload within .rodata.
    unsafe {
        (
            core::ptr::addr_of!(funos_user_smoke_start) as usize,
            core::ptr::addr_of!(funos_user_smoke_end) as usize,
        )
    }
}

#[cfg(feature = "user-fault-smoke")]
fn payload_bounds() -> (usize, usize) {
    // SAFETY: both labels bound the assembled fault payload within .rodata.
    unsafe {
        (
            core::ptr::addr_of!(funos_user_fault_start) as usize,
            core::ptr::addr_of!(funos_user_fault_end) as usize,
        )
    }
}

fn build_user_image(aspace: &mut mmu::UserAddressSpace) -> bool {
    let (start, end) = payload_bounds();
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
    let mut aspace = match mmu::UserAddressSpace::new() {
        Some(aspace) => aspace,
        None => panic!("x86_32: failed to create user address space"),
    };
    if !build_user_image(&mut aspace) {
        panic!("x86_32: failed to build user test image");
    }
    crate::console::print(format_args!("funos: user guards=ok\n"));
    init_gdt_tss();
    init_idt();

    crate::console::print(format_args!("funos: entering user mode\n"));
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
