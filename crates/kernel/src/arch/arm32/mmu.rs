//! arm32 (ARMv7-A) short-descriptor MMU and kernel W^X mapping.
//!
//! The M1 kernel runs with the MMU off. This module builds a short-descriptor
//! translation table (TTBCR.N = 0, a single 16 KiB first-level table) with:
//!
//! * usable RAM sections mapped Normal WB/WA, supervisor RW/NX;
//! * the 1 MiB section containing the kernel split into 4 KiB small pages;
//! * kernel text RO/X, rodata RO/NX, data/BSS RW/NX;
//! * the PL011 UART section mapped Device, supervisor RW/NX.
//!
//! The choice of short descriptors (rather than LPAE) keeps the target usable
//! on ARMv7 cores without LPAE. The first-level table is physically contiguous
//! and 16 KiB aligned, which is why the frame allocator gained a contiguous
//! aligned allocation primitive in M2.2.

use core::arch::asm;

use funos_abi::{BootInfo, MemoryKind, USER_SPACE_BASE_32};
use funos_kernel_core::alloc::MAX_PHYS_BYTES;

const PAGE_SIZE_U32: u32 = 4096;
const PAGE_SIZE_U64: u64 = PAGE_SIZE_U32 as u64;
const ONE_MIB: u32 = 1 << 20;
const L1_ENTRIES: usize = 4096;
const L2_ENTRIES: usize = 256;

const UART_BASE: u32 = crate::platform::qemu_virt::UART0_BASE as u32;
const UART_SECTION_BASE: u32 = UART_BASE & !(ONE_MIB - 1);

// First-level descriptors.
const DESC_SECTION: u32 = 0b10;
const DESC_PAGE_TABLE: u32 = 0b01;
const SECTION_B: u32 = 1 << 2;
const SECTION_C: u32 = 1 << 3;
const SECTION_XN: u32 = 1 << 4;
const AP0_SECTION: u32 = 1 << 10;
const TEX1_SECTION: u32 = 1 << 12;
const S_SECTION: u32 = 1 << 16;
const SECTION_ADDRESS_MASK: u32 = 0xFFF0_0000;

// Second-level small page descriptors (bits [1:0]: bit 1 must be 1, bit 0 is
// the XN bit for Small pages).
const DESC_SMALL_PAGE: u32 = 0b10;
const PAGE_XN: u32 = 1 << 0;
const PAGE_B: u32 = 1 << 2;
const PAGE_C: u32 = 1 << 3;
const AP0_PAGE: u32 = 1 << 4;
const TEX1_PAGE: u32 = 1 << 6;
const AP2_PAGE: u32 = 1 << 9;
const S_PAGE: u32 = 1 << 10;

// AP[1:0] with no user access:
// 001 = privileged RW, user none; 101 = privileged RO, user none.
const AP_PRIV_RW: u32 = 0b001;
const AP_PRIV_RO: u32 = 0b101;

// SCTLR bits.
const SCTLR_A: u32 = 1 << 1;
const SCTLR_M: u32 = 1 << 0;
const SCTLR_AFE: u32 = 1 << 29;
const SCTLR_TRE: u32 = 1 << 28;

extern "C" {
    static __kernel_start: u8;
    static __text_end: u8;
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __data_start: u8;
    static __kernel_end: u8;
}

fn direct_section_flags() -> u32 {
    DESC_SECTION | SECTION_B | SECTION_C | SECTION_XN | AP0_SECTION | TEX1_SECTION | S_SECTION
}

fn device_section_flags() -> u32 {
    // TEX=000, C=0, B=1: Shareable Device.
    DESC_SECTION | SECTION_B | SECTION_XN | AP0_SECTION
}

fn direct_page_flags() -> u32 {
    DESC_SMALL_PAGE | PAGE_XN | PAGE_B | PAGE_C | AP0_PAGE | TEX1_PAGE | S_PAGE
}

fn text_page_flags() -> u32 {
    // RO at PL1, no user access; TEX=001, C=1, B=1: Normal WB/WA.
    DESC_SMALL_PAGE | PAGE_B | PAGE_C | AP0_PAGE | AP2_PAGE | TEX1_PAGE | S_PAGE
}

fn rodata_page_flags() -> u32 {
    text_page_flags() | PAGE_XN
}

fn write_entry(table: u32, index: usize, value: u32) {
    // SAFETY: every table is a 4 KiB frame allocated for page tables (the L1
    // table is four contiguous aligned frames), index is in range, and the
    // frames are identity mapped while this runs.
    unsafe {
        ((table as usize) as *mut u32)
            .add(index)
            .write_volatile(value);
    }
}

fn read_entry(table: u32, index: usize) -> u32 {
    // SAFETY: same table contract as write_entry.
    unsafe { ((table as usize) as *mut u32).add(index).read_volatile() }
}

fn align_down_u64(value: u64, align: u64) -> u64 {
    value & !(align - 1)
}

fn align_up_u64(value: u64, align: u64) -> u64 {
    (value + align - 1) & !(align - 1)
}

fn alloc_page() -> u32 {
    match crate::memory::alloc_zeroed_page() {
        Some(address) => address as u32,
        None => panic!("arm32: out of physical frames for kernel page tables"),
    }
}

fn link_addr(symbol: *const u8) -> u32 {
    symbol as u32
}

fn ap_bits(entry: u32, page: bool) -> u32 {
    if page {
        ((entry >> 4) & 0b11) | (((entry >> 9) & 1) << 2)
    } else {
        ((entry >> 10) & 0b11) | (((entry >> 15) & 1) << 2)
    }
}

fn map_usable_sections(l1: u32, info: &BootInfo) -> usize {
    let mut mapped = 0usize;
    for region in info.memory() {
        if !matches!(region.kind, MemoryKind::Usable) || region.len == 0 {
            continue;
        }
        // ADR-0011: the top 1 GiB is the user window. Frames there are
        // reserved by the frame allocator and must not enter the kernel direct
        // map, otherwise future per-process roots would alias user mappings.
        let end = region
            .base
            .saturating_add(region.len)
            .min(USER_SPACE_BASE_32);
        let mut section = align_down_u64(region.base, ONE_MIB as u64);
        while section < end && section < MAX_PHYS_BYTES {
            let index = (section >> 20) as usize;
            if read_entry(l1, index) == 0 {
                write_entry(l1, index, (section as u32) | direct_section_flags());
                mapped += 1;
            }
            section += ONE_MIB as u64;
        }
    }
    mapped
}

fn map_uart_section(l1: u32) {
    let index = (UART_SECTION_BASE >> 20) as usize;
    if read_entry(l1, index) != 0 {
        panic!("arm32: UART section already mapped as RAM");
    }
    write_entry(l1, index, UART_SECTION_BASE | device_section_flags());
}

fn map_kernel_range(l2: u32, section_base: u32, start: u64, end: u64, flags: u32) {
    if end <= start {
        return;
    }
    let base = section_base as u64;
    let first = ((align_down_u64(start, PAGE_SIZE_U64) - base) / PAGE_SIZE_U64) as usize;
    let last = ((align_up_u64(end, PAGE_SIZE_U64) - base) / PAGE_SIZE_U64) as usize;
    if last > L2_ENTRIES {
        panic!("arm32: kernel image exceeds its 1 MiB W^X section");
    }
    let mut page = first;
    while page < last {
        let address = (base + (page as u64) * PAGE_SIZE_U64) as u32;
        write_entry(l2, page, address | flags);
        page += 1;
    }
}

fn map_kernel_section(
    l1: u32,
    l2: u32,
    kernel_section: u32,
    kernel_start: u64,
    text_end: u64,
    rodata_start: u64,
    rodata_end: u64,
    data_start: u64,
    kernel_end: u64,
) {
    let l1_index = (kernel_section >> 20) as usize;
    write_entry(l1, l1_index, l2 | DESC_PAGE_TABLE);

    let mut index = 0usize;
    while index < L2_ENTRIES {
        let address = kernel_section + (index as u32) * PAGE_SIZE_U32;
        write_entry(l2, index, address | direct_page_flags());
        index += 1;
    }

    map_kernel_range(
        l2,
        kernel_section,
        kernel_start,
        text_end,
        text_page_flags(),
    );
    map_kernel_range(
        l2,
        kernel_section,
        rodata_start,
        rodata_end,
        rodata_page_flags(),
    );
    map_kernel_range(
        l2,
        kernel_section,
        data_start,
        kernel_end,
        direct_page_flags(),
    );
}

fn check_page_range(
    l2: u32,
    section_base: u32,
    start: u64,
    end: u64,
    writable: bool,
    executable: bool,
) {
    if end <= start {
        panic!("arm32: empty W^X section");
    }
    let base = section_base as u64;
    let first = ((align_down_u64(start, PAGE_SIZE_U64) - base) / PAGE_SIZE_U64) as usize;
    let last = ((align_up_u64(end, PAGE_SIZE_U64) - base) / PAGE_SIZE_U64) as usize;
    let mut page = first;
    while page < last {
        let entry = read_entry(l2, page);
        if entry & DESC_SMALL_PAGE != DESC_SMALL_PAGE {
            panic!("arm32: kernel page missing from W^X mapping");
        }
        let expected_xn = if executable { 0 } else { PAGE_XN };
        if entry & PAGE_XN != expected_xn {
            panic!("arm32: kernel execute permission mismatch");
        }
        let ap = ap_bits(entry, true);
        let expected_ap = if writable { AP_PRIV_RW } else { AP_PRIV_RO };
        if ap != expected_ap {
            panic!("arm32: kernel access permission mismatch");
        }
        if entry & (PAGE_B | PAGE_C | TEX1_PAGE | S_PAGE) != (PAGE_B | PAGE_C | TEX1_PAGE | S_PAGE)
        {
            panic!("arm32: kernel page has unexpected memory attributes");
        }
        page += 1;
    }
}

fn check_l1(l1: u32, l2: u32, kernel_section: u32) {
    let mut index = 0usize;
    let mut saw_kernel_table = false;
    while index < L1_ENTRIES {
        let entry = read_entry(l1, index);
        if entry == 0 {
            index += 1;
            continue;
        }
        let section_base = entry & SECTION_ADDRESS_MASK;
        match entry & 0b11 {
            DESC_PAGE_TABLE => {
                let kernel_l1_index = (kernel_section >> 20) as usize;
                if index != kernel_l1_index || entry != (l2 | DESC_PAGE_TABLE) {
                    panic!("arm32: unexpected L1 page table descriptor");
                }
                saw_kernel_table = true;
            }
            DESC_SECTION => {
                if entry & SECTION_XN == 0 || ap_bits(entry, false) != AP_PRIV_RW {
                    panic!("arm32: section is not supervisor RW/NX");
                }
                if section_base == UART_SECTION_BASE {
                    let normal_attrs = SECTION_B | SECTION_C | TEX1_SECTION | S_SECTION;
                    if entry & normal_attrs != SECTION_B {
                        panic!("arm32: UART section is not Device memory");
                    }
                } else if entry & (SECTION_B | SECTION_C | TEX1_SECTION | S_SECTION)
                    != (SECTION_B | SECTION_C | TEX1_SECTION | S_SECTION)
                {
                    panic!("arm32: usable section is not Normal memory");
                }
            }
            _ => panic!("arm32: invalid L1 descriptor"),
        }
        index += 1;
    }
    if !saw_kernel_table {
        panic!("arm32: kernel L1 page table not installed");
    }
}

fn write_ttbcr(value: u32) {
    // SAFETY: TTBCR is an EL1 CP15 register; N=0 selects the 16 KiB TTBR0
    // table for the whole 4 GiB address space.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c2, c0, 2",
            in(reg) value,
            options(nostack, preserves_flags),
        );
    }
}

fn write_ttbr0(value: u32) {
    // SAFETY: TTBR0 is an EL1 CP15 register pointing at the 16 KiB aligned L1
    // table while the MMU is still off.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c2, c0, 0",
            in(reg) value,
            options(nostack, preserves_flags),
        );
    }
}

fn write_dacr(value: u32) {
    // SAFETY: domain 0 is set to Client so the AP bits of the descriptors are
    // enforced instead of being bypassed by manager mode.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c3, c0, 0",
            in(reg) value,
            options(nostack, preserves_flags),
        );
    }
}

fn invalidate_tlb() {
    // SAFETY: TLBIALL is an EL1 CP15 operation and invalidates the unified TLB
    // before the first translation-enabled instruction.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c8, c7, 0",
            in(reg) 0u32,
            options(nostack, preserves_flags),
        );
    }
}

fn read_sctlr() -> u32 {
    let value: u32;
    // SAFETY: SCTLR is a readable EL1 CP15 system control register.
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
    // SAFETY: SCTLR is an EL1 CP15 register; only M/AFE/TRE/A bits are touched.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c1, c0, 0",
            in(reg) value,
            options(nostack, preserves_flags),
        );
    }
}

fn enable_mmu(l1: u32) {
    // SAFETY: all translation-table entries are populated and the following
    // code/stack remain identity mapped. The TLB is invalidated before the MMU
    // is switched on; DSB/ISB provide the architectural ordering.
    unsafe {
        asm!("dsb", options(nostack));
        write_ttbcr(0);
        write_ttbr0(l1);
        write_dacr(0b01);
        invalidate_tlb();
        asm!("dsb", options(nostack));
        asm!("isb", options(nostack));

        let mut sctlr = read_sctlr();
        sctlr &= !(SCTLR_A | SCTLR_AFE | SCTLR_TRE);
        sctlr |= SCTLR_M;
        write_sctlr(sctlr);
        asm!("isb", options(nostack));
    }
}

/// Build and install the W^X kernel short-descriptor page tables.
pub fn enable_kernel_wx(info: &BootInfo) {
    // SAFETY: linker symbols are addresses; no reference to their contents is
    // created. The relevant sections are page aligned by the linker script.
    let (kernel_start, text_end, rodata_start, rodata_end, data_start, kernel_end) = unsafe {
        (
            link_addr(core::ptr::addr_of!(__kernel_start)),
            link_addr(core::ptr::addr_of!(__text_end)),
            link_addr(core::ptr::addr_of!(__rodata_start)),
            link_addr(core::ptr::addr_of!(__rodata_end)),
            link_addr(core::ptr::addr_of!(__data_start)),
            link_addr(core::ptr::addr_of!(__kernel_end)),
        )
    };

    let kernel_section = kernel_start & !(ONE_MIB - 1);
    if kernel_start != kernel_section {
        panic!("arm32: kernel image is not 1 MiB aligned");
    }
    if kernel_end > kernel_section + ONE_MIB {
        panic!("arm32: kernel image exceeds its 1 MiB mapping section");
    }
    if !(kernel_start as u64 <= text_end as u64
        && text_end <= rodata_start
        && rodata_start <= rodata_end
        && rodata_end <= data_start
        && data_start <= kernel_end)
    {
        panic!("arm32: unexpected kernel section order");
    }

    let l1 = match crate::memory::alloc_zeroed_pages_aligned(4, 4) {
        Some(address) => address as u32,
        None => panic!("arm32: out of contiguous frames for the L1 table"),
    };
    let kernel_l2 = alloc_page();

    let mapped_sections = map_usable_sections(l1, info);
    if mapped_sections == 0 {
        panic!("arm32: no usable RAM section to map");
    }

    map_uart_section(l1);
    map_kernel_section(
        l1,
        kernel_l2,
        kernel_section,
        kernel_start as u64,
        text_end as u64,
        rodata_start as u64,
        rodata_end as u64,
        data_start as u64,
        kernel_end as u64,
    );

    check_page_range(
        kernel_l2,
        kernel_section,
        kernel_start as u64,
        text_end as u64,
        false,
        true,
    );
    check_page_range(
        kernel_l2,
        kernel_section,
        rodata_start as u64,
        rodata_end as u64,
        false,
        false,
    );
    check_page_range(
        kernel_l2,
        kernel_section,
        data_start as u64,
        kernel_end as u64,
        true,
        false,
    );

    // No page in the kernel image may be both writable and executable.
    let first = ((kernel_start as u64 - kernel_section as u64) / PAGE_SIZE_U64) as usize;
    let last = ((align_up_u64(kernel_end as u64, PAGE_SIZE_U64) - kernel_section as u64)
        / PAGE_SIZE_U64) as usize;
    let mut page = first;
    while page < last {
        let entry = read_entry(kernel_l2, page);
        if ap_bits(entry, true) == AP_PRIV_RW && entry & PAGE_XN == 0 {
            panic!("arm32: RWX kernel mapping detected");
        }
        page += 1;
    }

    check_l1(l1, kernel_l2, kernel_section);
    enable_mmu(l1);
    crate::console::print(format_args!("funos: mmu=wx\n"));
}
