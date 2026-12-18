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
use core::sync::atomic::{AtomicU32, Ordering};

use funos_abi::{BootInfo, MemoryKind, USER_SPACE_BASE_32};
use funos_kernel_core::alloc::MAX_PHYS_BYTES;

#[cfg(feature = "user-smoke")]
use funos_abi::{user_guard_page_32, USER_PAGE_SIZE, USER_SPACE_END_32};

const PAGE_SIZE_U32: u32 = 4096;
const PAGE_SIZE_U64: u64 = PAGE_SIZE_U32 as u64;
const ONE_MIB: u32 = 1 << 20;
const L1_ENTRIES: usize = 4096;
const L2_ENTRIES: usize = 256;

const UART_BASE: u32 = crate::platform::board::UART0_BASE as u32;
const UART_SECTION_BASE: u32 = UART_BASE & !(ONE_MIB - 1);
const GIC_SECTION_BASE: u32 = (crate::platform::board::GICD_BASE as u32) & !(ONE_MIB - 1);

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
#[cfg(feature = "user-smoke")]
const AP1_PAGE: u32 = 1 << 5;
const TEX1_PAGE: u32 = 1 << 6;
const AP2_PAGE: u32 = 1 << 9;
const S_PAGE: u32 = 1 << 10;

// AP[1:0] with no user access:
// 001 = privileged RW, user none; 101 = privileged RO, user none.
const AP_PRIV_RW: u32 = 0b001;
const AP_PRIV_RO: u32 = 0b101;
#[cfg(feature = "user-smoke")]
const USER_L1_INDEX: usize = (USER_SPACE_BASE_32 >> 20) as usize;
#[cfg(feature = "user-smoke")]
const PAGE_TABLE_ADDRESS_MASK: u32 = 0xFFFF_FC00;

static KERNEL_ROOT: AtomicU32 = AtomicU32::new(0);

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

fn map_device_section(l1: u32, base: u32) {
    let index = (base >> 20) as usize;
    let existing = read_entry(l1, index);
    if existing == 0 {
        write_entry(l1, index, base | device_section_flags());
    } else if existing != (base | device_section_flags()) {
        panic!("arm32: device section already mapped with different attributes");
    }
}

fn map_uart_section(l1: u32) {
    map_device_section(l1, UART_SECTION_BASE);
}

fn map_gic_section(l1: u32) {
    let gicc_base = crate::platform::board::GICC_BASE as u32;
    if (gicc_base & !(ONE_MIB - 1)) != GIC_SECTION_BASE {
        panic!("arm32: GIC distributor and CPU interface are not in one section");
    }
    // On Allwinner H3 the UART and GIC are in the same 1 MiB peripheral section;
    // map_device_section accepts the already-mapped device section, while QEMU
    // virt's distinct UART/GIC sections are both mapped.
    map_device_section(l1, GIC_SECTION_BASE);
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
                if section_base == UART_SECTION_BASE || section_base == GIC_SECTION_BASE {
                    let normal_attrs = SECTION_B | SECTION_C | TEX1_SECTION | S_SECTION;
                    if entry & normal_attrs != SECTION_B {
                        panic!("arm32: device section is not Device memory");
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

/// Enable the shared W^X kernel mapping on a secondary CPU. The AP must
/// already have a valid kernel stack and run with interrupts masked.
pub fn enable_secondary_cpu() {
    let root = KERNEL_ROOT.load(Ordering::Acquire);
    if root == 0 {
        crate::arch::halt_forever();
    }
    enable_mmu(root);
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
    map_gic_section(l1);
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
    KERNEL_ROOT.store(l1, Ordering::Release);
    enable_mmu(l1);
    crate::console::print(format_args!("funos: mmu=wx\n"));
}

/// A private user address space in the 3-4 GiB window. The L1 table is the
/// same 16 KiB, 16 KiB-aligned shape required by TTBCR.N = 0.
#[cfg(feature = "user-smoke")]
pub struct UserAddressSpace {
    root: u32,
}

#[cfg(feature = "user-smoke")]
impl UserAddressSpace {
    pub fn new() -> Option<UserAddressSpace> {
        let kernel_root = KERNEL_ROOT.load(Ordering::Acquire);
        if kernel_root == 0 {
            return None;
        }
        let root = crate::memory::alloc_zeroed_pages_aligned(4, 4)? as u32;
        let mut index = 0usize;
        while index < L1_ENTRIES {
            write_entry(root, index, read_entry(kernel_root, index));
            index += 1;
        }
        // The kernel direct map stops below 3 GiB; clear the user window
        // explicitly so no callers can inherit a kernel section.
        index = USER_L1_INDEX;
        while index < L1_ENTRIES {
            write_entry(root, index, 0);
            index += 1;
        }
        Some(UserAddressSpace { root })
    }

    pub fn root(&self) -> u32 {
        self.root
    }

    /// Map one 4 KiB user page in the private 3-4 GiB window.
    pub fn map_page(&mut self, vaddr: u64, paddr: u64, writable: bool, executable: bool) -> bool {
        if vaddr < USER_SPACE_BASE_32 as u64
            || vaddr >= USER_SPACE_END_32
            || vaddr % USER_PAGE_SIZE != 0
            || paddr % USER_PAGE_SIZE != 0
            || paddr >= MAX_PHYS_BYTES
            || user_guard_page_32(vaddr)
        {
            return false;
        }
        let l1_index = (vaddr >> 20) as usize;
        if l1_index < USER_L1_INDEX || l1_index >= L1_ENTRIES {
            return false;
        }
        let l1 = read_entry(self.root, l1_index);
        let l2 = if l1 == 0 {
            let table = alloc_page();
            write_entry(self.root, l1_index, table | DESC_PAGE_TABLE);
            table
        } else if l1 & 0b11 == DESC_PAGE_TABLE {
            l1 & PAGE_TABLE_ADDRESS_MASK
        } else {
            return false;
        };
        let l2_index = ((vaddr >> 12) & 0xff) as usize;
        if read_entry(l2, l2_index) & DESC_SMALL_PAGE != 0 {
            return false;
        }
        let mut flags =
            DESC_SMALL_PAGE | PAGE_B | PAGE_C | AP0_PAGE | AP1_PAGE | TEX1_PAGE | S_PAGE;
        if !writable {
            // AP=111: privileged and user read-only. For writable data the
            // AP0|AP1 bits already encode AP=011 (privileged and user RW).
            flags |= AP2_PAGE;
        }
        if !executable {
            flags |= PAGE_XN;
        }
        write_entry(l2, l2_index, (paddr as u32) | flags);
        true
    }

    pub fn page_present(&self, vaddr: u64) -> bool {
        user_page_present(self.root, vaddr)
    }
}

#[cfg(feature = "user-smoke")]
fn user_page_present(root: u32, vaddr: u64) -> bool {
    if vaddr < USER_SPACE_BASE_32 as u64 || vaddr >= USER_SPACE_END_32 || user_guard_page_32(vaddr)
    {
        return false;
    }
    let l1_index = (vaddr >> 20) as usize;
    if l1_index < USER_L1_INDEX || l1_index >= L1_ENTRIES {
        return false;
    }
    let l1 = read_entry(root, l1_index);
    if l1 & 0b11 != DESC_PAGE_TABLE {
        return false;
    }
    let l2 = l1 & PAGE_TABLE_ADDRESS_MASK;
    let leaf = read_entry(l2, ((vaddr >> 12) & 0xff) as usize);
    leaf & DESC_SMALL_PAGE != 0 && (ap_bits(leaf, true) & 0b010) != 0
}

#[cfg(feature = "smp-sched-smoke")]
pub(crate) fn tlb_current_root() -> usize {
    current_root() as usize
}

#[cfg(feature = "user-smoke")]
fn current_root() -> u32 {
    let root: u32;
    // SAFETY: reading TTBR0 is a privileged, side-effect-free operation.
    unsafe {
        asm!(
            "mrc p15, 0, {0}, c2, c0, 0",
            out(reg) root,
            options(nomem, nostack, preserves_flags),
        );
    }
    root & 0xFFFF_C000
}

#[cfg(feature = "task-smoke")]
pub(crate) fn kernel_root() -> u32 {
    KERNEL_ROOT.load(Ordering::Acquire)
}

#[cfg(feature = "task-smoke")]
pub(crate) fn switch_root(root: u32) {
    if current_root() == root {
        return;
    }
    // SAFETY: the target root maps the shared supervisor kernel and the proc's
    // user pages; the current kernel code/stack remain mapped.
    unsafe {
        asm!(
            "mcr p15, 0, {0}, c2, c0, 0",
            in(reg) root,
            options(nostack, preserves_flags),
        );
        asm!(
            "mcr p15, 0, {0}, c8, c7, 0",
            in(reg) 0u32,
            options(nostack, preserves_flags),
        );
        asm!("dsb", options(nostack));
        asm!("isb", options(nostack));
    }
}

#[cfg(feature = "task-tlb-smoke")]
pub(crate) fn unmap_user_page(root: usize, vaddr: usize) -> bool {
    let vaddr = vaddr as u64;
    if vaddr < USER_SPACE_BASE_32 as u64
        || vaddr >= USER_SPACE_END_32
        || vaddr % USER_PAGE_SIZE != 0
        || user_guard_page_32(vaddr)
    {
        return false;
    }
    let l1_index = (vaddr >> 20) as usize;
    if l1_index < USER_L1_INDEX || l1_index >= L1_ENTRIES {
        return false;
    }
    let l1 = read_entry(root as u32, l1_index);
    if l1 & 0b11 != DESC_PAGE_TABLE {
        return false;
    }
    let l2 = l1 & PAGE_TABLE_ADDRESS_MASK;
    let index = ((vaddr >> 12) & 0xff) as usize;
    let leaf = read_entry(l2, index);
    if leaf & DESC_SMALL_PAGE == 0 {
        return false;
    }
    write_entry(l2, index, 0);
    true
}

/// Invalidate the local TLB for a modified mapping. M2 is single-CPU; the
/// cross-CPU IPI part of a real shootdown belongs to the M3.5 SMP gate.
#[cfg(feature = "sched-smoke")]
pub(crate) fn tlb_shootdown(root: usize, _vaddr: usize, length: usize) -> bool {
    if length == 0 || current_root() != root as u32 {
        return false;
    }
    // SAFETY: page tables were modified by the caller. A full unified-TLB
    // invalidation is used because the M2 user mappings are global/ASID-0 and
    // per-page TLBIMVA does not reliably remove those entries on ARMv7.
    unsafe {
        asm!("dsb", options(nostack));
        invalidate_tlb();
        asm!("dsb", options(nostack));
        asm!("isb", options(nostack));
    }
    true
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn user_page_writable(root: u32, vaddr: u64) -> bool {
    if !user_page_present(root, vaddr) {
        return false;
    }
    let l1 = read_entry(root, (vaddr >> 20) as usize);
    if l1 & 0b11 != DESC_PAGE_TABLE {
        return false;
    }
    let l2 = l1 & PAGE_TABLE_ADDRESS_MASK;
    let leaf = read_entry(l2, ((vaddr >> 12) & 0xff) as usize);
    leaf & DESC_SMALL_PAGE != 0 && ap_bits(leaf, true) == 0b011
}

#[cfg(feature = "user-smoke")]
pub fn copy_from_user_current(src: u64, dst: &mut [u8]) -> bool {
    if dst.is_empty() {
        return true;
    }
    let len = dst.len() as u64;
    let end = match src.checked_add(len) {
        Some(end) => end,
        None => return false,
    };
    if src < USER_SPACE_BASE_32 as u64 || end > USER_SPACE_END_32 {
        return false;
    }
    let root = current_root();
    if root == 0 {
        return false;
    }
    let mut page = src & !(USER_PAGE_SIZE - 1);
    let last = (end + USER_PAGE_SIZE - 1) & !(USER_PAGE_SIZE - 1);
    while page < last {
        if !user_page_present(root, page) {
            return false;
        }
        page += USER_PAGE_SIZE;
    }
    // SAFETY: every page was verified present, user-accessible, and inside the
    // user window; the kernel's direct mapping makes the copy addressable.
    unsafe {
        core::ptr::copy_nonoverlapping(src as *const u8, dst.as_mut_ptr(), dst.len());
    }
    true
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
pub fn copy_to_user_current(dst: u64, src: &[u8]) -> bool {
    if src.is_empty() {
        return true;
    }
    let len = src.len() as u64;
    let end = match dst.checked_add(len) {
        Some(end) => end,
        None => return false,
    };
    if dst < USER_SPACE_BASE_32 as u64 || end > USER_SPACE_END_32 {
        return false;
    }
    let root = current_root();
    if root == 0 {
        return false;
    }
    let mut page = dst & !(USER_PAGE_SIZE - 1);
    let last = (end + USER_PAGE_SIZE - 1) & !(USER_PAGE_SIZE - 1);
    while page < last {
        if !user_page_writable(root, page) {
            return false;
        }
        page += USER_PAGE_SIZE;
    }
    // SAFETY: every page was verified present, user-accessible, writable, and
    // inside the user window; the current address space maps it.
    unsafe {
        core::ptr::copy_nonoverlapping(src.as_ptr(), dst as *mut u8, src.len());
    }
    true
}
#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
pub fn validate_user_write_current(dst: u64, len: usize) -> bool {
    if len == 0 {
        return true;
    }
    let len = len as u64;
    let end = match dst.checked_add(len) {
        Some(end) => end,
        None => return false,
    };
    if dst < USER_SPACE_BASE_32 as u64 || end > USER_SPACE_END_32 {
        return false;
    }
    let root = current_root();
    if root == 0 {
        return false;
    }
    let mut page = dst & !(USER_PAGE_SIZE - 1);
    let last = (end + USER_PAGE_SIZE - 1) & !(USER_PAGE_SIZE - 1);
    while page < last {
        if !user_page_writable(root, page) {
            return false;
        }
        page += USER_PAGE_SIZE;
    }
    true
}

#[cfg(feature = "task-smoke")]
fn release_frame(address: u64) {
    if address != 0 {
        crate::memory::free_zeroed_pages(address, 1);
    }
}

#[cfg(feature = "task-smoke")]
pub(crate) fn destroy_user_address_space(root: usize) {
    if root == 0 {
        return;
    }
    let l1 = root as u32;
    let mut l1_index = USER_L1_INDEX;
    while l1_index < L1_ENTRIES {
        let entry = read_entry(l1, l1_index);
        if entry & 0b11 == DESC_PAGE_TABLE {
            let l2 = entry & PAGE_TABLE_ADDRESS_MASK;
            let mut l2_index = 0usize;
            while l2_index < L2_ENTRIES {
                let leaf = read_entry(l2, l2_index);
                if leaf & 0b11 == DESC_SMALL_PAGE {
                    release_frame((leaf & 0xFFFF_F000) as u64);
                }
                l2_index += 1;
            }
            release_frame(l2 as u64);
        }
        l1_index += 1;
    }
    // The ARMv7 root is the 16 KiB, 16 KiB-aligned L1 table (4 frames).
    crate::memory::free_zeroed_pages(l1 as u64, 4);
}
