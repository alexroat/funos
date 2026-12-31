//! arm64 stage-1 MMU and kernel W^X mapping.
//!
//! The M1 kernel executes with the MMU off. This module builds a 4 KiB-granule,
//! 48-bit-VA stage-1 table tree for the boot CPU:
//!
//! * usable RAM regions are identity/direct mapped as Normal memory, RW/NX;
//! * the PL011 UART page is mapped Device-nGnRnE, supervisor-only;
//! * the 2 MiB block containing the kernel image is split into 4 KiB pages so
//!   text is RO/X, rodata is RO/NX, and data/BSS are RW/NX.
//!
//! Only the boot CPU is active in M2; per-process roots and ASIDs come with the
//! address-space increment. The kernel is mapped supervisor-only in TTBR0 for
//! now; TTBR1 is disabled (EPD1).

use core::arch::asm;
use core::sync::atomic::{AtomicU64, Ordering};

#[cfg(feature = "user-smoke")]
use crate::sync::IrqLock;
use capax_abi::{BootInfo, MemoryKind};
use capax_kernel_core::alloc::MAX_PHYS_BYTES;

#[cfg(feature = "user-smoke")]
use capax_abi::{
    user_device_page_64, user_dma_page_64, user_guard_page_64, user_surface_page_64,
    USER_PAGE_SIZE, USER_SPACE_BASE_64, USER_SPACE_END_64,
};
#[cfg(feature = "task-smoke")]
use capax_abi::{
    user_shared_page_64, USER_ANON_BASE_64, USER_ANON_PAGES_MAX, USER_DEVICE_BASE_64,
    USER_DEVICE_PAGES_MAX, USER_DEVICE_STRIDE_PAGES, USER_DMA_BASE_64, USER_DMA_PAGES_MAX,
    USER_SHARED_BASE_64, USER_SHARED_PAGES_MAX, USER_SURFACE_BASE_64, USER_SURFACE_PAGES_MAX,
};

const PAGE_SIZE_U64: u64 = 4096;
const TWO_MIB: u64 = 2 * 1024 * 1024;
const ENTRIES_PER_TABLE: usize = 512;

// Descriptor low-bit types.
const DESC_TABLE: u64 = 0b11;
const DESC_BLOCK: u64 = 0b01;
const DESC_PAGE: u64 = 0b11;

// MAIR attrs: index 0 = Device-nGnRnE, index 1 = Normal WB/WA.
const ATTR_NORMAL: u64 = 1 << 2;
#[cfg(feature = "user-smoke")]
const ATTR_MASK: u64 = 0b111 << 2;
const SH_INNER: u64 = 0b11 << 8;
const AF: u64 = 1 << 10;
const AP_RO_EL1: u64 = 0b10 << 6;
const AP_MASK: u64 = 0b11 << 6;
const PXN: u64 = 1 << 53;
const UXN: u64 = 1 << 54;

#[cfg(feature = "user-smoke")]
const AP_USER_RW: u64 = 0b01 << 6;
#[cfg(feature = "user-smoke")]
const AP_USER_RO: u64 = 0b11 << 6;
#[cfg(feature = "user-smoke")]
const ADDRESS_MASK: u64 = 0x0000_ffff_ffff_f000;
#[cfg(feature = "user-smoke")]
const USER_L0_INDEX: usize = ((USER_SPACE_BASE_64 >> 39) & 0x1ff) as usize;

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
const COW_PAGES_MAX: usize = 512;

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
#[derive(Clone, Copy)]
struct CowEntry {
    paddr: u64,
    refs: u32,
    used: bool,
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
const EMPTY_COW: CowEntry = CowEntry {
    paddr: 0,
    refs: 0,
    used: false,
};

/// Shared copy-on-write frames. A frame is entered when fork shares a writable
/// private page; each mapping contributes one reference. Frames leave the table
/// when the last mapping is destroyed or the last reference copies out.
#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
static COW_PAGES: IrqLock<[CowEntry; COW_PAGES_MAX]> = IrqLock::new([EMPTY_COW; COW_PAGES_MAX]);

static KERNEL_ROOT: AtomicU64 = AtomicU64::new(0);

#[cfg(feature = "user-smoke")]
const ASID_SLOTS: usize = 64;
#[cfg(feature = "user-smoke")]
#[derive(Clone, Copy)]
struct AsidSlot {
    root: u64,
    asid: u8,
}
#[cfg(feature = "user-smoke")]
const EMPTY_ASID: AsidSlot = AsidSlot { root: 0, asid: 0 };
#[cfg(feature = "user-smoke")]
static ASID_TABLE: IrqLock<[AsidSlot; ASID_SLOTS]> = IrqLock::new([EMPTY_ASID; ASID_SLOTS]);

#[cfg(feature = "user-smoke")]
fn asid_register(root: u64) -> Option<u8> {
    let mut table = ASID_TABLE.lock();
    let slot = table.iter().position(|entry| entry.root == 0)?;
    let mut candidate = 1u16;
    while candidate <= 255 {
        if !table.iter().any(|entry| entry.asid as u16 == candidate) {
            table[slot] = AsidSlot {
                root,
                asid: candidate as u8,
            };
            return Some(candidate as u8);
        }
        candidate += 1;
    }
    None
}

#[cfg(feature = "user-smoke")]
#[cfg(feature = "task-smoke")]
fn asid_lookup(root: u64) -> u8 {
    let table = ASID_TABLE.lock();
    let mut index = 0usize;
    while index < ASID_SLOTS {
        if table[index].root == root {
            return table[index].asid;
        }
        index += 1;
    }
    0
}

#[cfg(feature = "user-smoke")]
#[cfg(feature = "task-smoke")]
fn asid_release(root: u64) {
    let mut table = ASID_TABLE.lock();
    let mut index = 0usize;
    while index < ASID_SLOTS {
        if table[index].root == root {
            table[index] = EMPTY_ASID;
            return;
        }
        index += 1;
    }
}

// TCR_EL1: 48-bit TTBR0 VA, 4 KiB granule, inner-shareable WB/WA walks,
// TTBR1 walks disabled (EPD1=1). IPS is filled from ID_AA64MMFR0_EL1.
const TCR_T0SZ_48BIT: u64 = 16;
const TCR_IRGN0_WBWA: u64 = 1 << 8;
const TCR_ORGN0_WBWA: u64 = 1 << 10;
const TCR_SH0_INNER: u64 = 0b11 << 12;
const TCR_EPD1: u64 = 1 << 23;

const MAIR_EL1_VALUE: u64 = 0x0000_0000_0000_FF00;

const UART_BASE: u64 = crate::platform::board::UART0_BASE as u64;
const GICD_BASE: u64 = crate::platform::board::GICD_BASE as u64;
const GICC_BASE: u64 = crate::platform::board::GICC_BASE as u64;

extern "C" {
    static __kernel_start: u8;
    static __text_end: u8;
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __data_start: u8;
    static __kernel_end: u8;
}

fn text_page_flags() -> u64 {
    DESC_PAGE | ATTR_NORMAL | SH_INNER | AF | AP_RO_EL1 | UXN
}

fn rodata_page_flags() -> u64 {
    text_page_flags() | PXN
}

fn rw_page_flags() -> u64 {
    DESC_PAGE | ATTR_NORMAL | SH_INNER | AF | PXN | UXN
}

fn direct_block_flags() -> u64 {
    DESC_BLOCK | ATTR_NORMAL | SH_INNER | AF | PXN | UXN
}

fn device_page_flags() -> u64 {
    // AttrIndx 0 (Device-nGnRnE), AP=00, no shareability, AF, execute-never.
    DESC_PAGE | AF | PXN | UXN
}

fn write_entry(table: u64, index: usize, value: u64) {
    // SAFETY: every table is a page-aligned 4 KiB frame allocated for page
    // tables and index is < 512. Before MMU enable the frames are identity
    // accessible; afterwards they remain covered by the direct map. Volatile
    // stores keep page-table writes ordered before the MMU/TLB sequence.
    unsafe {
        (table as *mut u64).add(index).write_volatile(value);
    }
}

fn read_entry(table: u64, index: usize) -> u64 {
    // SAFETY: same table contract as write_entry.
    unsafe { (table as *mut u64).add(index).read_volatile() }
}

fn align_up(value: u64, align: u64) -> u64 {
    (value + align - 1) & !(align - 1)
}

fn align_down(value: u64, align: u64) -> u64 {
    value & !(align - 1)
}

fn alloc_page() -> u64 {
    match crate::memory::alloc_zeroed_page() {
        Some(address) => address,
        None => panic!("arm64: out of physical frames for kernel page tables"),
    }
}

fn link_addr(symbol: *const u8) -> u64 {
    symbol as u64
}

fn physical_address_limit() -> u64 {
    let mmfr0: u64;
    // SAFETY: ID_AA64MMFR0_EL1 is a read-only EL1 identification register.
    unsafe {
        asm!(
            "mrs {0}, id_aa64mmfr0_el1",
            out(reg) mmfr0,
            options(nomem, nostack, preserves_flags),
        );
    }
    let parange = mmfr0 & 0xF;
    // IPS uses the same encoding for 32..48-bit PA. Our first allocator and
    // page tables only cover 4 GiB, so clamping to 48-bit is sufficient.
    if parange > 5 {
        5
    } else {
        parange
    }
}

fn map_usable_ranges(page_directories: &[u64; 4], info: &BootInfo) -> usize {
    // L1 entries point at the four L2 tables; they were installed by the
    // caller. This function only fills L2 entries.
    let mut mapped_blocks = 0usize;
    for region in info.memory() {
        if !matches!(region.kind, MemoryKind::Usable) || region.len == 0 {
            continue;
        }
        let end = region.base.saturating_add(region.len).min(MAX_PHYS_BYTES);
        let mut block = align_down(region.base, TWO_MIB);
        while block < end {
            let l1_index = (block >> 30) as usize;
            if l1_index >= page_directories.len() {
                break;
            }
            let l2_index = ((block >> 21) & (ENTRIES_PER_TABLE as u64 - 1)) as usize;
            let table = page_directories[l1_index];
            if read_entry(table, l2_index) == 0 {
                write_entry(table, l2_index, block | direct_block_flags());
                mapped_blocks += 1;
            }
            block += TWO_MIB;
        }
    }
    mapped_blocks
}

fn map_kernel_block(
    l2: &mut [u64; 4],
    kernel_block: u64,
    l3: u64,
    kernel_start: u64,
    text_end: u64,
    rodata_start: u64,
    rodata_end: u64,
    data_start: u64,
    kernel_end: u64,
) {
    let l1_index = (kernel_block >> 30) as usize;
    let l2_index = ((kernel_block >> 21) & (ENTRIES_PER_TABLE as u64 - 1)) as usize;
    write_entry(l2[l1_index], l2_index, l3 | DESC_TABLE);

    // The full 2 MiB block is direct-mapped RW/NX first; section ranges then
    // receive stricter permissions.
    let mut page = 0usize;
    while page < ENTRIES_PER_TABLE {
        let address = kernel_block + (page as u64) * PAGE_SIZE_U64;
        write_entry(l3, page, address | rw_page_flags());
        page += 1;
    }

    map_kernel_range(l3, kernel_block, kernel_start, text_end, text_page_flags());
    map_kernel_range(
        l3,
        kernel_block,
        rodata_start,
        rodata_end,
        rodata_page_flags(),
    );
    map_kernel_range(l3, kernel_block, data_start, kernel_end, rw_page_flags());
}

fn map_kernel_range(l3: u64, block_base: u64, start: u64, end: u64, flags: u64) {
    if end <= start {
        return;
    }
    let first = ((align_down(start, PAGE_SIZE_U64) - block_base) / PAGE_SIZE_U64) as usize;
    let last = ((align_up(end, PAGE_SIZE_U64) - block_base) / PAGE_SIZE_U64) as usize;
    if last > ENTRIES_PER_TABLE {
        panic!("arm64: kernel image exceeds its 2 MiB mapping block");
    }
    let mut page = first;
    while page < last {
        let address = block_base + (page as u64) * PAGE_SIZE_U64;
        write_entry(l3, page, address | flags);
        page += 1;
    }
}

fn check_kernel_range(
    l3: u64,
    block_base: u64,
    start: u64,
    end: u64,
    writable: bool,
    executable: bool,
) {
    if end <= start {
        panic!("arm64: empty W^X section");
    }
    let first = ((align_down(start, PAGE_SIZE_U64) - block_base) / PAGE_SIZE_U64) as usize;
    let last = ((align_up(end, PAGE_SIZE_U64) - block_base) / PAGE_SIZE_U64) as usize;
    let mut page = first;
    while page < last {
        let entry = read_entry(l3, page);
        if entry & 0b11 != DESC_PAGE {
            panic!("arm64: kernel page missing from W^X mapping");
        }
        if entry & AF == 0 {
            panic!("arm64: kernel page lacks AF");
        }
        let ap = entry & AP_MASK;
        if writable {
            if ap != 0 {
                panic!("arm64: kernel data page is not EL1-writable");
            }
        } else if ap != AP_RO_EL1 {
            panic!("arm64: kernel text/rodata page is writable");
        }
        let is_executable = entry & PXN == 0;
        if is_executable != executable {
            panic!("arm64: kernel execute permission mismatch");
        }
        if entry & UXN == 0 {
            panic!("arm64: kernel page is user-executable");
        }
        page += 1;
    }
}

fn map_uart(page_directories: &[u64; 4], l3: u64) {
    let uart = UART_BASE;
    let block = align_down(uart, TWO_MIB);
    let l1_index = (block >> 30) as usize;
    let l2_index = ((block >> 21) & (ENTRIES_PER_TABLE as u64 - 1)) as usize;
    if l1_index >= page_directories.len() {
        panic!("arm64: UART outside direct-map tables");
    }
    if read_entry(page_directories[l1_index], l2_index) != 0 {
        panic!("arm64: UART block already mapped as RAM");
    }
    write_entry(page_directories[l1_index], l2_index, l3 | DESC_TABLE);
    let page_index = ((uart >> 12) & (ENTRIES_PER_TABLE as u64 - 1)) as usize;
    write_entry(
        l3,
        page_index,
        (uart & !(PAGE_SIZE_U64 - 1)) | device_page_flags(),
    );
}

fn map_gic(page_directories: &[u64; 4], l3: u64) {
    let gicd = GICD_BASE;
    let gicc = GICC_BASE;
    let block = align_down(gicd, TWO_MIB);
    if align_down(gicc, TWO_MIB) != block {
        panic!("arm64: GIC windows are not in the same 2 MiB block");
    }
    let l1_index = (block >> 30) as usize;
    let l2_index = ((block >> 21) & (ENTRIES_PER_TABLE as u64 - 1)) as usize;
    if l1_index >= page_directories.len() {
        panic!("arm64: GIC outside direct-map tables");
    }
    if read_entry(page_directories[l1_index], l2_index) != 0 {
        panic!("arm64: GIC block already mapped as RAM");
    }
    write_entry(page_directories[l1_index], l2_index, l3 | DESC_TABLE);
    write_entry(
        l3,
        ((gicd >> 12) & (ENTRIES_PER_TABLE as u64 - 1)) as usize,
        (gicd & !(PAGE_SIZE_U64 - 1)) | device_page_flags(),
    );
    write_entry(
        l3,
        ((gicc >> 12) & (ENTRIES_PER_TABLE as u64 - 1)) as usize,
        (gicc & !(PAGE_SIZE_U64 - 1)) | device_page_flags(),
    );
}

fn check_direct_map(page_directories: &[u64; 4]) {
    let mut directory_index = 0usize;
    while directory_index < page_directories.len() {
        let table = page_directories[directory_index];
        let mut entry_index = 0usize;
        while entry_index < ENTRIES_PER_TABLE {
            let entry = read_entry(table, entry_index);
            let kind = entry & 0b11;
            if kind == DESC_BLOCK {
                if entry & AF == 0 || entry & PXN == 0 || entry & UXN == 0 {
                    panic!("arm64: direct-map block is not AF/NX");
                }
                if entry & AP_MASK != 0 {
                    panic!("arm64: direct-map block is not EL1-RW");
                }
            } else if kind != 0 && kind != DESC_TABLE {
                panic!("arm64: unexpected L2 descriptor");
            }
            entry_index += 1;
        }
        directory_index += 1;
    }
}

#[repr(C, align(4096))]
struct EarlyPageTables {
    l0: [u64; 512],
    l1: [u64; 512],
    l2_low: [u64; 512],
    l2_ram: [u64; 512],
}

static mut EARLY_PAGE_TABLES: EarlyPageTables = EarlyPageTables {
    l0: [0; 512],
    l1: [0; 512],
    l2_low: [0; 512],
    l2_ram: [0; 512],
};

/// Install a temporary identity map before any atomic operation or lock is
/// used. With the MMU off, ARM memory defaults to Device and exclusive
/// accesses (spinlocks) are not reliable on real hardware. The final W^X
/// kernel tables replace this map after BootInfo parsing and allocator setup.
pub fn enable_early_identity_map() {
    // SAFETY: called once on the boot CPU with the MMU off; the BSS was cleared
    // by the boot stub. No allocator or lock is touched.
    unsafe {
        let tables = &mut *core::ptr::addr_of_mut!(EARLY_PAGE_TABLES);
        let l0 = tables.l0.as_mut_ptr();
        let l1 = tables.l1.as_mut_ptr();
        let l2_low = tables.l2_low.as_mut_ptr();
        let l2_ram = tables.l2_ram.as_mut_ptr();
        let l1_addr = l1 as u64;
        let l2_low_addr = l2_low as u64;
        let l2_ram_addr = l2_ram as u64;
        core::ptr::write_volatile(l0, l1_addr | DESC_TABLE);
        core::ptr::write_volatile(l1, l2_low_addr | DESC_TABLE);
        core::ptr::write_volatile(l1.add(1), l2_ram_addr | DESC_TABLE);
        // 0..160 MiB is Device memory (UART, GIC and other virtio-mmio).
        let device_flags = DESC_BLOCK | SH_INNER | AF | PXN | UXN;
        let mut index = 0usize;
        while index < 512 {
            core::ptr::write_volatile(l2_low.add(index), (index as u64) * TWO_MIB | device_flags);
            index += 1;
        }
        // Map the first 1 GiB of RAM at 0x40000000 as Normal, EL1-executable.
        let ram_flags = DESC_BLOCK | ATTR_NORMAL | SH_INNER | AF | UXN;
        index = 0;
        while index < 512 {
            core::ptr::write_volatile(
                l2_ram.add(index),
                0x4000_0000u64 + (index as u64) * TWO_MIB | ram_flags,
            );
            index += 1;
        }
        enable_mmu(l0 as u64, physical_address_limit());
    }
}

fn enable_mmu(page_table_root: u64, ips: u64) {
    let tcr = TCR_T0SZ_48BIT
        | (TCR_T0SZ_48BIT << 16)
        | TCR_IRGN0_WBWA
        | TCR_ORGN0_WBWA
        | TCR_SH0_INNER
        | TCR_EPD1
        | (ips << 32);

    // SAFETY: TTBR0/TCR/MAIR are EL1 system registers. The tables are fully
    // populated and visible; the DSB/ISB and TLB invalidation sequence makes
    // them visible before SCTLR_EL1.M enables translation. The kernel identity
    // mapping covers the following instructions and stack.
    unsafe {
        asm!("dsb ishst", options(nostack));
        asm!(
            "msr mair_el1, {0}",
            in(reg) MAIR_EL1_VALUE,
            options(nostack, preserves_flags),
        );
        asm!(
            "msr tcr_el1, {0}",
            in(reg) tcr,
            options(nostack, preserves_flags),
        );
        asm!(
            "msr ttbr0_el1, {0}",
            in(reg) page_table_root,
            options(nostack, preserves_flags),
        );
        asm!("isb", options(nostack));
        asm!("tlbi vmalle1", options(nostack));
        asm!("dsb sy", options(nostack));
        asm!("isb", options(nostack));

        let mut sctlr: u64;
        asm!(
            "mrs {0}, sctlr_el1",
            out(reg) sctlr,
            options(nomem, nostack, preserves_flags),
        );
        sctlr |= 1; // M: enable stage-1 translation.
        asm!(
            "msr sctlr_el1, {0}",
            in(reg) sctlr,
            options(nostack, preserves_flags),
        );
        asm!("isb", options(nostack));
    }
}

/// Build and install the W^X kernel page tables from the boot memory map.
pub fn enable_kernel_wx(info: &BootInfo) {
    // SAFETY: linker symbols are addresses; no reference to their contents is
    // created, and the linker script page-aligns the relevant sections.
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

    if kernel_start % TWO_MIB != 0 {
        panic!("arm64: kernel image is not 2 MiB aligned");
    }
    if kernel_end > kernel_start + TWO_MIB {
        panic!("arm64: kernel image exceeds its 2 MiB mapping block");
    }
    if !(kernel_start <= text_end
        && text_end <= rodata_start
        && rodata_start <= rodata_end
        && rodata_end <= data_start
        && data_start <= kernel_end)
    {
        panic!("arm64: unexpected kernel section order");
    }

    let l0 = alloc_page();
    let l1 = alloc_page();
    let mut page_directories = [0u64; 4];
    for table in &mut page_directories {
        *table = alloc_page();
    }
    let kernel_l3 = alloc_page();
    let uart_l3 = alloc_page();
    let gic_l3 = alloc_page();

    write_entry(l0, 0, l1 | DESC_TABLE);
    let mut index = 0usize;
    while index < page_directories.len() {
        write_entry(l1, index, page_directories[index] | DESC_TABLE);
        index += 1;
    }

    let mapped_blocks = map_usable_ranges(&page_directories, info);
    if mapped_blocks == 0 {
        panic!("arm64: no usable RAM block to map");
    }

    let kernel_block = align_down(kernel_start, TWO_MIB);
    map_kernel_block(
        &mut page_directories,
        kernel_block,
        kernel_l3,
        kernel_start,
        text_end,
        rodata_start,
        rodata_end,
        data_start,
        kernel_end,
    );
    map_uart(&page_directories, uart_l3);
    map_gic(&page_directories, gic_l3);

    // Self-checks run before translation is enabled; the old code is still
    // executing but the tables are complete and visible.
    check_kernel_range(kernel_l3, kernel_block, kernel_start, text_end, false, true);
    check_kernel_range(
        kernel_l3,
        kernel_block,
        rodata_start,
        rodata_end,
        false,
        false,
    );
    check_kernel_range(kernel_l3, kernel_block, data_start, kernel_end, true, false);

    let first = ((kernel_start - kernel_block) / PAGE_SIZE_U64) as usize;
    let last = ((align_up(kernel_end, PAGE_SIZE_U64) - kernel_block) / PAGE_SIZE_U64) as usize;
    let mut page = first;
    while page < last {
        let entry = read_entry(kernel_l3, page);
        if entry & AP_MASK == 0 && entry & PXN == 0 {
            panic!("arm64: RWX kernel mapping detected");
        }
        page += 1;
    }

    let uart_block = align_down(UART_BASE, TWO_MIB);
    let uart_l1 = (uart_block >> 30) as usize;
    let uart_l2 = ((uart_block >> 21) & (ENTRIES_PER_TABLE as u64 - 1)) as usize;
    let uart_l3_entry = read_entry(page_directories[uart_l1], uart_l2);
    if uart_l3_entry & 0b11 != DESC_TABLE {
        panic!("arm64: UART L3 table not installed");
    }
    let uart_page = read_entry(uart_l3, ((UART_BASE >> 12) & 0x1ff) as usize);
    if uart_page & AF == 0 || uart_page & PXN == 0 || uart_page & UXN == 0 {
        panic!("arm64: UART page mapping is not valid");
    }
    let gic_block = align_down(GICD_BASE, TWO_MIB);
    let gic_l1 = (gic_block >> 30) as usize;
    let gic_l2 = ((gic_block >> 21) & (ENTRIES_PER_TABLE as u64 - 1)) as usize;
    let gic_l3_entry = read_entry(page_directories[gic_l1], gic_l2);
    if gic_l3_entry & 0b11 != DESC_TABLE {
        panic!("arm64: GIC L3 table not installed");
    }
    let gicd_page = read_entry(gic_l3, ((GICD_BASE >> 12) & 0x1ff) as usize);
    let gicc_page = read_entry(gic_l3, ((GICC_BASE >> 12) & 0x1ff) as usize);
    if gicd_page & AF == 0
        || gicd_page & PXN == 0
        || gicd_page & UXN == 0
        || gicc_page & AF == 0
        || gicc_page & PXN == 0
        || gicc_page & UXN == 0
    {
        panic!("arm64: GIC page mapping is not valid");
    }

    check_direct_map(&page_directories);

    KERNEL_ROOT.store(l0, Ordering::Release);

    let ips = physical_address_limit();
    enable_mmu(l0, ips);
    crate::console::print(format_args!("capax: mmu=wx\n"));
}

/// Enable stage-1 translation on a secondary CPU using the boot CPU's shared
/// W^X kernel root. The AP must already have a valid kernel stack.
pub fn enable_secondary_cpu() {
    let root = KERNEL_ROOT.load(Ordering::Acquire);
    if root == 0 {
        crate::arch::halt_forever();
    }
    let ips = physical_address_limit();
    enable_mmu(root, ips);
}

/// A private user address space. TTBR0 keeps the supervisor kernel mappings
/// and adds a private user subtree in L0 entry 2.
#[cfg(feature = "user-smoke")]
pub struct UserAddressSpace {
    root: u64,
}

#[cfg(feature = "user-smoke")]
impl UserAddressSpace {
    pub fn new() -> Option<UserAddressSpace> {
        let kernel_root = KERNEL_ROOT.load(Ordering::Acquire);
        if kernel_root == 0 {
            return None;
        }
        let root = alloc_page();
        let mut index = 0usize;
        while index < ENTRIES_PER_TABLE {
            write_entry(root, index, read_entry(kernel_root, index));
            index += 1;
        }
        write_entry(root, USER_L0_INDEX, 0);
        if asid_register(root).is_none() {
            return None;
        }
        Some(UserAddressSpace { root })
    }

    pub fn root(&self) -> u64 {
        self.root
    }

    /// Map one 4 KiB user page. Guard pages, non-user addresses, overlapping
    /// mappings, and non-page-aligned arguments are rejected.
    pub fn map_page(&mut self, vaddr: u64, paddr: u64, writable: bool, executable: bool) -> bool {
        map_page_in_root(self.root, vaddr, paddr, writable, executable)
    }

    pub fn page_present(&self, vaddr: u64) -> bool {
        user_page_present(self.root, vaddr)
    }
}

#[cfg(feature = "user-smoke")]
fn map_user_page_raw(root: u64, vaddr: u64, paddr: u64, flags: u64) -> bool {
    if vaddr < USER_SPACE_BASE_64
        || vaddr >= USER_SPACE_END_64
        || vaddr % USER_PAGE_SIZE != 0
        || paddr % USER_PAGE_SIZE != 0
        || paddr >= MAX_PHYS_BYTES
        || user_guard_page_64(vaddr)
    {
        return false;
    }
    if ((vaddr >> 39) & 0x1ff) as usize != USER_L0_INDEX {
        return false;
    }
    let l1_index = ((vaddr >> 30) & 0x1ff) as usize;
    let l2_index = ((vaddr >> 21) & 0x1ff) as usize;
    let l3_index = ((vaddr >> 12) & 0x1ff) as usize;

    let mut table = root;
    let indices = [USER_L0_INDEX, l1_index, l2_index];
    let mut depth = 0usize;
    while depth < indices.len() {
        match next_user_table(table, indices[depth]) {
            Some(next) => {
                table = next;
                depth += 1;
            }
            None => return false,
        }
    }
    if read_entry(table, l3_index) & DESC_PAGE != 0 {
        return false;
    }
    write_entry(table, l3_index, paddr | flags);
    true
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn unmap_user_page_raw(root: u64, vaddr: u64) -> bool {
    if vaddr < USER_SPACE_BASE_64
        || vaddr >= USER_SPACE_END_64
        || vaddr % USER_PAGE_SIZE != 0
        || user_guard_page_64(vaddr)
    {
        return false;
    }
    if ((vaddr >> 39) & 0x1ff) as usize != USER_L0_INDEX {
        return false;
    }
    let l1_entry = read_entry(root, USER_L0_INDEX);
    if l1_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l2_entry = read_entry(l1_entry & ADDRESS_MASK, ((vaddr >> 30) & 0x1ff) as usize);
    if l2_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l3_entry = read_entry(l2_entry & ADDRESS_MASK, ((vaddr >> 21) & 0x1ff) as usize);
    if l3_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l3 = l3_entry & ADDRESS_MASK;
    let index = ((vaddr >> 12) & 0x1ff) as usize;
    if read_entry(l3, index) & DESC_PAGE != DESC_PAGE {
        return false;
    }
    write_entry(l3, index, 0);
    true
}

#[cfg(feature = "user-smoke")]
fn map_page_in_root(root: u64, vaddr: u64, paddr: u64, writable: bool, executable: bool) -> bool {
    // Normal user memory never occupies the device window. Only the explicit
    // device-mapping path may install Device-nGnRnE pages there.
    if user_device_page_64(vaddr) || user_dma_page_64(vaddr) || user_surface_page_64(vaddr) {
        return false;
    }
    let mut flags = DESC_PAGE | ATTR_NORMAL | SH_INNER | AF | PXN;
    if writable {
        flags |= AP_USER_RW;
    } else {
        flags |= AP_USER_RO;
    }
    if !executable {
        flags |= UXN;
    }
    map_user_page_raw(root, vaddr, paddr, flags)
}

/// Map a device MMIO range into the current user address space at the fixed
/// per-device slot. All pages use Device-nGnRnE attributes, are user-accessible,
/// and are never treated as normal user memory by syscall copy validation.
#[cfg(feature = "task-smoke")]
pub(crate) fn map_user_device_pages_current(
    index: usize,
    paddr: u64,
    pages: usize,
    writable: bool,
) -> bool {
    let stride = USER_DEVICE_STRIDE_PAGES as usize;
    let max_devices = USER_DEVICE_PAGES_MAX as usize / stride;
    if index >= max_devices
        || pages == 0
        || pages > stride
        || paddr == 0
        || paddr % PAGE_SIZE_U64 != 0
        || paddr >= MAX_PHYS_BYTES
    {
        return false;
    }
    let root = current_root();
    if root == 0 {
        return false;
    }
    let slot = USER_DEVICE_BASE_64 + (index as u64) * stride as u64 * PAGE_SIZE_U64;
    let mut flags = DESC_PAGE | AF | PXN | UXN;
    if writable {
        flags |= AP_USER_RW;
    } else {
        flags |= AP_USER_RO;
    }
    let mut page = 0usize;
    while page < pages {
        let vaddr = slot + (page as u64) * PAGE_SIZE_U64;
        if !user_device_page_64(vaddr)
            || !map_user_page_raw(root, vaddr, paddr + (page as u64) * PAGE_SIZE_U64, flags)
        {
            return false;
        }
        page += 1;
    }
    // SAFETY: mappings were added to the active user address space; flush the
    // local TLB so the device pages are visible immediately.
    unsafe {
        asm!(
            "dsb ish",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            options(nostack, preserves_flags),
        );
    }
    true
}

/// Map a contiguous DMA or surface buffer into the current user address space
/// at the corresponding fixed window. All pages must be freshly unmapped; on a
/// page-table allocation failure the already-installed leaves are removed.
#[cfg(feature = "task-smoke")]
pub(crate) fn map_user_buffer_pages_current(
    base: u64,
    pages: usize,
    surface: bool,
    writable: bool,
) -> bool {
    let (window, max_pages) = if surface {
        (USER_SURFACE_BASE_64, USER_SURFACE_PAGES_MAX)
    } else {
        (USER_DMA_BASE_64, USER_DMA_PAGES_MAX)
    };
    if pages == 0 || pages > max_pages as usize || base == 0 || base % PAGE_SIZE_U64 != 0 {
        return false;
    }
    let bytes = match (pages as u64).checked_mul(PAGE_SIZE_U64) {
        Some(bytes) => bytes,
        None => return false,
    };
    if base
        .checked_add(bytes)
        .map_or(true, |end| end > MAX_PHYS_BYTES)
    {
        return false;
    }
    let root = current_root();
    if root == 0 {
        return false;
    }
    let mut index = 0usize;
    while index < pages {
        if user_page_present(root, window + (index as u64) * PAGE_SIZE_U64) {
            return false;
        }
        index += 1;
    }
    let mut flags = DESC_PAGE | ATTR_NORMAL | SH_INNER | AF | PXN | UXN;
    if writable {
        flags |= AP_USER_RW;
    } else {
        flags |= AP_USER_RO;
    }
    let mut mapped = 0usize;
    while mapped < pages {
        let vaddr = window + (mapped as u64) * PAGE_SIZE_U64;
        let paddr = base + (mapped as u64) * PAGE_SIZE_U64;
        if !map_user_page_raw(root, vaddr, paddr, flags) {
            let mut rollback = 0usize;
            while rollback < mapped {
                let _ = unmap_user_page_raw(root, window + (rollback as u64) * PAGE_SIZE_U64);
                rollback += 1;
            }
            // SAFETY: rollback removed leaves from the active user root.
            unsafe {
                asm!(
                    "dsb ish",
                    "tlbi vmalle1",
                    "dsb sy",
                    "isb",
                    options(nostack, preserves_flags),
                );
            }
            return false;
        }
        mapped += 1;
    }
    // SAFETY: mappings were added to the active user address space.
    unsafe {
        asm!(
            "dsb ish",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            options(nostack, preserves_flags),
        );
    }
    true
}

/// Map a shared-memory object's frames into the current user address space at
/// the fixed shared window. Page tables are allocated as needed; the frames
/// themselves remain owned by the SharedMemory record and are skipped by
/// private-tree teardown.
#[cfg(feature = "task-smoke")]
pub(crate) fn map_user_shared_pages_current(frames: &[u64], writable: bool) -> bool {
    if frames.is_empty() || frames.len() > USER_SHARED_PAGES_MAX as usize {
        return false;
    }
    let root = current_root();
    let mut index = 0usize;
    while index < frames.len() {
        let vaddr = USER_SHARED_BASE_64 + (index as u64) * USER_PAGE_SIZE;
        if !map_page_in_root(root, vaddr, frames[index], writable, false) {
            return false;
        }
        index += 1;
    }
    // SAFETY: a mapping was added to the active user address space; flush the
    // local TLB so the new translation is visible immediately.
    unsafe {
        asm!(
            "dsb ish",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            options(nostack, preserves_flags),
        );
    }
    true
}
#[cfg(feature = "task-smoke")]
pub(crate) fn map_user_anon_pages_current(frames: &[u64], base: u64, writable: bool) -> bool {
    if frames.is_empty() || frames.len() > USER_ANON_PAGES_MAX as usize {
        return false;
    }
    if base < USER_ANON_BASE_64
        || base % USER_PAGE_SIZE != 0
        || base + (frames.len() as u64) * USER_PAGE_SIZE
            > USER_ANON_BASE_64 + USER_ANON_PAGES_MAX * USER_PAGE_SIZE
    {
        return false;
    }
    let root = current_root();
    let mut index = 0usize;
    while index < frames.len() {
        let vaddr = base + (index as u64) * USER_PAGE_SIZE;
        if !map_page_in_root(root, vaddr, frames[index], writable, false) {
            return false;
        }
        index += 1;
    }
    // SAFETY: the current user address space gained translations; flush the
    // local TLB so the mapping is visible to the caller immediately.
    unsafe {
        asm!(
            "dsb ish",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            options(nostack, preserves_flags),
        );
    }
    true
}
#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
pub(crate) fn protect_user_anon_pages_current(base: u64, pages: usize, writable: bool) -> bool {
    if pages == 0
        || pages > USER_ANON_PAGES_MAX as usize
        || base < USER_ANON_BASE_64
        || base % USER_PAGE_SIZE != 0
        || base + (pages as u64) * USER_PAGE_SIZE
            > USER_ANON_BASE_64 + USER_ANON_PAGES_MAX * USER_PAGE_SIZE
    {
        return false;
    }
    let root = current_root();
    let mut index = 0usize;
    while index < pages {
        let vaddr = base + (index as u64) * USER_PAGE_SIZE;
        let l1_entry = read_entry(root, USER_L0_INDEX);
        if l1_entry & 0b11 != DESC_TABLE {
            return false;
        }
        let l2_entry = read_entry(l1_entry & ADDRESS_MASK, ((vaddr >> 30) & 0x1ff) as usize);
        if l2_entry & 0b11 != DESC_TABLE {
            return false;
        }
        let l3_entry = read_entry(l2_entry & ADDRESS_MASK, ((vaddr >> 21) & 0x1ff) as usize);
        if l3_entry & 0b11 != DESC_TABLE {
            return false;
        }
        let l3 = l3_entry & ADDRESS_MASK;
        let slot = ((vaddr >> 12) & 0x1ff) as usize;
        let leaf = read_entry(l3, slot);
        if leaf & DESC_PAGE != DESC_PAGE {
            return false;
        }
        if writable {
            if leaf & AP_MASK != AP_USER_RW {
                let paddr = leaf & ADDRESS_MASK;
                if cow_has_page(paddr) {
                    if !handle_cow_write_fault(vaddr) {
                        return false;
                    }
                } else {
                    write_entry(l3, slot, (leaf & !AP_MASK) | AP_USER_RW);
                }
            }
        } else if leaf & AP_MASK != AP_USER_RO {
            write_entry(l3, slot, (leaf & !AP_MASK) | AP_USER_RO);
        }
        index += 1;
    }
    let _ = crate::tlb::shootdown(
        root as usize,
        base as usize,
        pages * USER_PAGE_SIZE as usize,
    );
    true
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
pub(crate) fn unmap_user_anon_pages_current(base: u64, pages: usize) -> bool {
    if pages == 0
        || pages > USER_ANON_PAGES_MAX as usize
        || base < USER_ANON_BASE_64
        || base % USER_PAGE_SIZE != 0
        || base + (pages as u64) * USER_PAGE_SIZE
            > USER_ANON_BASE_64 + USER_ANON_PAGES_MAX * USER_PAGE_SIZE
    {
        return false;
    }
    let root = current_root();
    let mut index = 0usize;
    while index < pages {
        let vaddr = base + (index as u64) * USER_PAGE_SIZE;
        let l1_entry = read_entry(root, USER_L0_INDEX);
        if l1_entry & 0b11 != DESC_TABLE {
            return false;
        }
        let l2_entry = read_entry(l1_entry & ADDRESS_MASK, ((vaddr >> 30) & 0x1ff) as usize);
        if l2_entry & 0b11 != DESC_TABLE {
            return false;
        }
        let l3_entry = read_entry(l2_entry & ADDRESS_MASK, ((vaddr >> 21) & 0x1ff) as usize);
        if l3_entry & 0b11 != DESC_TABLE {
            return false;
        }
        let leaf = read_entry(l3_entry & ADDRESS_MASK, ((vaddr >> 12) & 0x1ff) as usize);
        if leaf & DESC_PAGE != DESC_PAGE {
            return false;
        }
        index += 1;
    }
    index = 0;
    while index < pages {
        let vaddr = base + (index as u64) * USER_PAGE_SIZE;
        let l1_entry = read_entry(root, USER_L0_INDEX);
        let l2_entry = read_entry(l1_entry & ADDRESS_MASK, ((vaddr >> 30) & 0x1ff) as usize);
        let l3_entry = read_entry(l2_entry & ADDRESS_MASK, ((vaddr >> 21) & 0x1ff) as usize);
        let l3 = l3_entry & ADDRESS_MASK;
        let slot = ((vaddr >> 12) & 0x1ff) as usize;
        let leaf = read_entry(l3, slot);
        let paddr = leaf & ADDRESS_MASK;
        write_entry(l3, slot, 0);
        if cow_release_page(paddr) {
            release_frame(paddr);
        }
        index += 1;
    }
    // SAFETY: the current user address space lost translations; flush the TLB.
    unsafe {
        asm!(
            "dsb ish",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            options(nostack, preserves_flags),
        );
    }
    true
}

#[cfg(feature = "user-smoke")]
fn next_user_table(table: u64, index: usize) -> Option<u64> {
    let entry = read_entry(table, index);
    if entry & 0b11 == DESC_TABLE {
        return Some(entry & ADDRESS_MASK);
    }
    if entry & 0b11 != 0 {
        return None;
    }
    let next = alloc_page();
    write_entry(table, index, next | DESC_TABLE);
    Some(next)
}

#[cfg(feature = "user-smoke")]
fn user_page_present(root: u64, vaddr: u64) -> bool {
    if vaddr < USER_SPACE_BASE_64 || vaddr >= USER_SPACE_END_64 || user_guard_page_64(vaddr) {
        return false;
    }
    let l0_index = ((vaddr >> 39) & 0x1ff) as usize;
    if l0_index != USER_L0_INDEX {
        return false;
    }
    let l1_entry = read_entry(root, l0_index);
    if l1_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l1 = l1_entry & ADDRESS_MASK;
    let l2_entry = read_entry(l1, ((vaddr >> 30) & 0x1ff) as usize);
    if l2_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l2 = l2_entry & ADDRESS_MASK;
    let l3_entry = read_entry(l2, ((vaddr >> 21) & 0x1ff) as usize);
    if l3_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l3 = l3_entry & ADDRESS_MASK;
    let leaf = read_entry(l3, ((vaddr >> 12) & 0x1ff) as usize);
    leaf & DESC_PAGE == DESC_PAGE
        && leaf & AF != 0
        && leaf & (1 << 6) != 0
        && leaf & ATTR_MASK == ATTR_NORMAL
}

#[cfg(feature = "smp-sched-smoke")]
pub(crate) fn tlb_current_root() -> usize {
    current_root() as usize
}

#[cfg(feature = "user-smoke")]
fn current_root() -> u64 {
    let root: u64;
    // SAFETY: reading TTBR0_EL1 is a privileged, side-effect-free operation.
    unsafe {
        asm!(
            "mrs {0}, ttbr0_el1",
            out(reg) root,
            options(nomem, nostack, preserves_flags),
        );
    }
    root & ADDRESS_MASK
}

#[cfg(feature = "task-smoke")]
pub(crate) fn kernel_root() -> u64 {
    KERNEL_ROOT.load(Ordering::Acquire)
}

#[cfg(feature = "task-smoke")]
pub(crate) fn switch_root(root: u64) {
    if current_root() == root {
        return;
    }
    // SAFETY: the target root maps the shared supervisor kernel and the proc's
    // user pages; the current kernel code/stack remain mapped.
    let asid = if root == KERNEL_ROOT.load(Ordering::Acquire) {
        0u64
    } else {
        let value = asid_lookup(root) as u64;
        if value == 0 {
            ((root >> 12) & 0xff).max(1)
        } else {
            value
        }
    };
    let ttbr = root | (asid << 48) | (asid << 56);
    unsafe {
        asm!(
            "msr ttbr0_el1, {0}",
            "dsb ish",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            in(reg) ttbr,
            options(nostack, preserves_flags),
        );
    }
}

/// Copy a byte range from the current user address space after validating
/// every page. The caller must be running with the user address space active.

#[cfg(feature = "task-tlb-smoke")]
pub(crate) fn unmap_user_page(root: usize, vaddr: usize) -> bool {
    let vaddr = vaddr as u64;
    if vaddr < USER_SPACE_BASE_64
        || vaddr >= USER_SPACE_END_64
        || vaddr % USER_PAGE_SIZE != 0
        || user_guard_page_64(vaddr)
        || ((vaddr >> 39) & 0x1ff) as usize != USER_L0_INDEX
    {
        return false;
    }
    let l1_entry = read_entry(root as u64, USER_L0_INDEX);
    if l1_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l1 = l1_entry & ADDRESS_MASK;
    let l2_entry = read_entry(l1, ((vaddr >> 30) & 0x1ff) as usize);
    if l2_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l2 = l2_entry & ADDRESS_MASK;
    let l3_entry = read_entry(l2, ((vaddr >> 21) & 0x1ff) as usize);
    if l3_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l3 = l3_entry & ADDRESS_MASK;
    let index = ((vaddr >> 12) & 0x1ff) as usize;
    let leaf = read_entry(l3, index);
    if leaf & DESC_PAGE != DESC_PAGE {
        return false;
    }
    write_entry(l3, index, 0);
    true
}

/// Invalidate the local TLB for a modified mapping. M2 is single-CPU; the
/// cross-CPU IPI part of a real shootdown belongs to the M3.5 SMP gate.
#[cfg(feature = "sched-smoke")]
pub(crate) fn tlb_shootdown(root: usize, _vaddr: usize, _length: usize) -> bool {
    if current_root() != root as u64 {
        return false;
    }
    // SAFETY: the page tables were modified by the caller and the target root
    // is the active one. A full local flush is conservative and correct for the
    // current single-CPU test path.
    unsafe {
        asm!(
            "dsb ishst",
            "tlbi vmalle1",
            "dsb sy",
            "isb",
            options(nostack, preserves_flags),
        );
    }
    true
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn user_page_writable(root: u64, vaddr: u64) -> bool {
    if !user_page_present(root, vaddr) {
        return false;
    }
    let l0_index = ((vaddr >> 39) & 0x1ff) as usize;
    let l1_entry = read_entry(root, l0_index);
    if l1_entry & 0b11 != DESC_TABLE {
        return false;
    }
    let l2 = read_entry(l1_entry & ADDRESS_MASK, ((vaddr >> 30) & 0x1ff) as usize);
    if l2 & 0b11 != DESC_TABLE {
        return false;
    }
    let l3 = read_entry(l2 & ADDRESS_MASK, ((vaddr >> 21) & 0x1ff) as usize);
    if l3 & 0b11 != DESC_TABLE {
        return false;
    }
    let leaf = read_entry(l3 & ADDRESS_MASK, ((vaddr >> 12) & 0x1ff) as usize);
    leaf & DESC_PAGE == DESC_PAGE && leaf & AF != 0 && leaf & AP_MASK == AP_USER_RW
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn user_page_make_writable(root: u64, vaddr: u64) -> bool {
    if user_page_writable(root, vaddr) {
        return true;
    }
    if !user_page_present(root, vaddr) || root != current_root() {
        return false;
    }
    // A private page shared copy-on-write is mapped read-only. Syscall copies
    // write through the kernel direct map, so they must break COW themselves
    // before storing; otherwise validation would reject a logically writable
    // page or the copy would modify the shared physical frame.
    handle_cow_write_fault(vaddr)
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
    if src < USER_SPACE_BASE_64 || end > USER_SPACE_END_64 {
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
    // user window; the current address space maps it and the kernel runs at
    // EL1 with caches disabled in M2.3.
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
    if dst < USER_SPACE_BASE_64 || end > USER_SPACE_END_64 {
        return false;
    }
    let root = current_root();
    if root == 0 {
        return false;
    }
    let mut page = dst & !(USER_PAGE_SIZE - 1);
    let last = (end + USER_PAGE_SIZE - 1) & !(USER_PAGE_SIZE - 1);
    while page < last {
        if !user_page_make_writable(root, page) {
            return false;
        }
        page += USER_PAGE_SIZE;
    }
    // SAFETY: every page is present, user-accessible and privately writable
    // (COW pages were broken above), and inside the user window.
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
    if dst < USER_SPACE_BASE_64 || end > USER_SPACE_END_64 {
        return false;
    }
    let root = current_root();
    if root == 0 {
        return false;
    }
    let mut page = dst & !(USER_PAGE_SIZE - 1);
    let last = (end + USER_PAGE_SIZE - 1) & !(USER_PAGE_SIZE - 1);
    while page < last {
        if !user_page_make_writable(root, page) {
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

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn cow_find(table: &[CowEntry; COW_PAGES_MAX], paddr: u64) -> Option<usize> {
    let mut index = 0usize;
    while index < COW_PAGES_MAX {
        if table[index].used && table[index].paddr == paddr {
            return Some(index);
        }
        index += 1;
    }
    None
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn cow_has_page(paddr: u64) -> bool {
    let table = COW_PAGES.lock();
    cow_find(&table, paddr).is_some()
}

/// Add one mapping reference for a shared writable page. A new entry starts
/// with two mappings (parent and child); an existing entry gains the child.
#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn cow_share_page(paddr: u64) -> bool {
    if paddr == 0 {
        return false;
    }
    let mut table = COW_PAGES.lock();
    if let Some(index) = cow_find(&table, paddr) {
        if table[index].refs == u32::MAX {
            return false;
        }
        table[index].refs += 1;
        return true;
    }
    let mut index = 0usize;
    while index < COW_PAGES_MAX {
        if !table[index].used {
            table[index].paddr = paddr;
            table[index].refs = 2;
            table[index].used = true;
            return true;
        }
        index += 1;
    }
    false
}

/// Drop one mapping reference. Returns true when the physical frame may be
/// freed (it was not shared or this was the last reference).
#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn cow_release_page(paddr: u64) -> bool {
    let mut table = COW_PAGES.lock();
    if let Some(index) = cow_find(&table, paddr) {
        if table[index].refs > 1 {
            table[index].refs -= 1;
            false
        } else {
            table[index].used = false;
            table[index].paddr = 0;
            table[index].refs = 0;
            true
        }
    } else {
        true
    }
}

/// Handle a write permission fault on a CoW page. Returns true if the mapping
/// was fixed and the faulting instruction may be retried.
#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
pub(crate) fn handle_cow_write_fault(vaddr: u64) -> bool {
    if vaddr < USER_SPACE_BASE_64
        || vaddr >= USER_SPACE_END_64
        || user_guard_page_64(vaddr)
        || user_shared_page_64(vaddr)
        || user_device_page_64(vaddr)
        || user_dma_page_64(vaddr)
        || user_surface_page_64(vaddr)
    {
        return false;
    }
    let root = current_root();
    if root == 0 {
        return false;
    }
    let l1 = {
        let entry = read_entry(root, USER_L0_INDEX);
        if entry & 0b11 != DESC_TABLE {
            return false;
        }
        entry & ADDRESS_MASK
    };
    let l2 = {
        let entry = read_entry(l1, ((vaddr >> 30) & 0x1ff) as usize);
        if entry & 0b11 != DESC_TABLE {
            return false;
        }
        entry & ADDRESS_MASK
    };
    let l3 = {
        let entry = read_entry(l2, ((vaddr >> 21) & 0x1ff) as usize);
        if entry & 0b11 != DESC_TABLE {
            return false;
        }
        entry & ADDRESS_MASK
    };
    let leaf_index = ((vaddr >> 12) & 0x1ff) as usize;
    let leaf = read_entry(l3, leaf_index);
    if leaf & DESC_PAGE != DESC_PAGE || leaf & AP_MASK == AP_USER_RW {
        return false;
    }
    let paddr = leaf & ADDRESS_MASK;

    // Hold the table lock while deciding and updating this process's PTE so a
    // concurrent fork cannot add a reference after the final owner goes away.
    let mut table = COW_PAGES.lock();
    let index = match cow_find(&table, paddr) {
        Some(index) => index,
        None => return false,
    };
    let refs = table[index].refs;
    if refs == 1 {
        write_entry(l3, leaf_index, (leaf & !AP_MASK) | AP_USER_RW);
        drop(table);
        let _ = crate::tlb::shootdown(
            root as usize,
            (vaddr & !(USER_PAGE_SIZE - 1)) as usize,
            USER_PAGE_SIZE as usize,
        );
        return true;
    }
    let frame = match crate::memory::alloc_zeroed_page() {
        Some(frame) => frame,
        None => return false,
    };
    // SAFETY: both frames are page-aligned RAM owned by the kernel/process,
    // and the kernel direct map makes physical addresses readable/writable.
    unsafe {
        core::ptr::copy_nonoverlapping(
            paddr as *const u8,
            frame as *mut u8,
            USER_PAGE_SIZE as usize,
        );
    }
    let new_leaf = (leaf & !ADDRESS_MASK & !AP_MASK) | frame | AP_USER_RW;
    write_entry(l3, leaf_index, new_leaf);
    table[index].refs -= 1;
    drop(table);
    let _ = crate::tlb::shootdown(
        root as usize,
        (vaddr & !(USER_PAGE_SIZE - 1)) as usize,
        USER_PAGE_SIZE as usize,
    );
    true
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn clone_user_pages(parent_root: u64, child: &mut UserAddressSpace) -> Option<()> {
    let child_root = child.root();
    let mut parent_cow = false;
    let l1_entry = read_entry(parent_root, USER_L0_INDEX);
    if l1_entry & 0b11 != DESC_TABLE {
        return Some(());
    }
    let l1 = l1_entry & ADDRESS_MASK;
    let mut l1_index = 0usize;
    while l1_index < ENTRIES_PER_TABLE {
        let l2_entry = read_entry(l1, l1_index);
        if l2_entry & 0b11 == DESC_TABLE {
            let l2 = l2_entry & ADDRESS_MASK;
            let mut l2_index = 0usize;
            while l2_index < ENTRIES_PER_TABLE {
                let l3_entry = read_entry(l2, l2_index);
                if l3_entry & 0b11 == DESC_TABLE {
                    let l3 = l3_entry & ADDRESS_MASK;
                    let mut l3_index = 0usize;
                    while l3_index < ENTRIES_PER_TABLE {
                        let leaf = read_entry(l3, l3_index);
                        if leaf & DESC_PAGE == DESC_PAGE {
                            let vaddr = ((USER_L0_INDEX as u64) << 39)
                                | ((l1_index as u64) << 30)
                                | ((l2_index as u64) << 21)
                                | ((l3_index as u64) << 12);
                            let special = user_shared_page_64(vaddr)
                                || user_device_page_64(vaddr)
                                || user_dma_page_64(vaddr)
                                || user_surface_page_64(vaddr);
                            if !special && !user_guard_page_64(vaddr) {
                                let paddr = leaf & ADDRESS_MASK;
                                let executable = (leaf & UXN) == 0;
                                let writable = (leaf & AP_MASK) == AP_USER_RW;
                                let logical_writable = writable || cow_has_page(paddr);
                                if logical_writable && cow_share_page(paddr) {
                                    if !child.map_page(vaddr, paddr, false, executable) {
                                        if parent_cow {
                                            let _ = crate::tlb::shootdown(
                                                parent_root as usize,
                                                0,
                                                USER_PAGE_SIZE as usize,
                                            );
                                        }
                                        return None;
                                    }
                                    if writable {
                                        write_entry(l3, l3_index, (leaf & !AP_MASK) | AP_USER_RO);
                                        parent_cow = true;
                                    }
                                } else {
                                    let frame = match crate::memory::alloc_zeroed_page() {
                                        Some(frame) => frame,
                                        None => {
                                            if parent_cow {
                                                let _ = crate::tlb::shootdown(
                                                    parent_root as usize,
                                                    0,
                                                    USER_PAGE_SIZE as usize,
                                                );
                                            }
                                            return None;
                                        }
                                    };
                                    // SAFETY: the parent PTE is present, RAM is
                                    // identity mapped, and both frames are owned
                                    // by the kernel for this clone.
                                    unsafe {
                                        core::ptr::copy_nonoverlapping(
                                            paddr as *const u8,
                                            frame as *mut u8,
                                            USER_PAGE_SIZE as usize,
                                        );
                                    }
                                    if !child.map_page(vaddr, frame, logical_writable, executable) {
                                        crate::memory::free_zeroed_pages(frame, 1);
                                        if parent_cow {
                                            let _ = crate::tlb::shootdown(
                                                parent_root as usize,
                                                0,
                                                USER_PAGE_SIZE as usize,
                                            );
                                        }
                                        return None;
                                    }
                                }
                            } else if special {
                                // Shared, device, DMA and surface windows are
                                // inherited by mapping the same frames/device
                                // pages with the parent's attributes. Their
                                // objects are retained by the full capability
                                // clone, and address-space teardown skips these
                                // windows.
                                let paddr = leaf & ADDRESS_MASK;
                                let flags = leaf & !ADDRESS_MASK;
                                if !map_user_page_raw(child_root, vaddr, paddr, flags) {
                                    if parent_cow {
                                        let _ = crate::tlb::shootdown(
                                            parent_root as usize,
                                            0,
                                            USER_PAGE_SIZE as usize,
                                        );
                                    }
                                    return None;
                                }
                            }
                        }
                        l3_index += 1;
                    }
                }
                l2_index += 1;
            }
        }
        l1_index += 1;
    }
    if parent_cow {
        let _ = crate::tlb::shootdown(parent_root as usize, 0, USER_PAGE_SIZE as usize);
    }
    Some(())
}

/// Clone the current user address space (normal private pages). Shared/device/
/// DMA/surface windows are not copied in this arm64 bring-up.
#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
pub fn clone_current_user_address_space() -> Option<usize> {
    let parent_root = current_root();
    if parent_root == 0 {
        return None;
    }
    let mut child = UserAddressSpace::new()?;
    let root = child.root();
    if clone_user_pages(parent_root, &mut child).is_none() {
        destroy_user_address_space(root as usize);
        return None;
    }
    Some(root as usize)
}

#[cfg(feature = "task-smoke")]
pub(crate) fn destroy_user_address_space(root: usize) {
    if root == 0 {
        return;
    }
    let l0 = root as u64;
    let l1_entry = read_entry(l0, USER_L0_INDEX);
    if l1_entry & 0b11 == DESC_TABLE {
        let l1 = l1_entry & ADDRESS_MASK;
        let mut l1_index = 0usize;
        while l1_index < ENTRIES_PER_TABLE {
            let l2_entry = read_entry(l1, l1_index);
            if l2_entry & 0b11 == DESC_TABLE {
                let l2 = l2_entry & ADDRESS_MASK;
                let mut l2_index = 0usize;
                while l2_index < ENTRIES_PER_TABLE {
                    let l3_entry = read_entry(l2, l2_index);
                    if l3_entry & 0b11 == DESC_TABLE {
                        let l3 = l3_entry & ADDRESS_MASK;
                        let mut l3_index = 0usize;
                        while l3_index < ENTRIES_PER_TABLE {
                            let leaf = read_entry(l3, l3_index);
                            let vaddr = ((USER_L0_INDEX as u64) << 39)
                                | ((l1_index as u64) << 30)
                                | ((l2_index as u64) << 21)
                                | ((l3_index as u64) << 12);
                            if leaf & DESC_PAGE == DESC_PAGE
                                && !user_shared_page_64(vaddr)
                                && !user_device_page_64(vaddr)
                                && !user_dma_page_64(vaddr)
                                && !user_surface_page_64(vaddr)
                            {
                                let paddr = leaf & ADDRESS_MASK;
                                if cow_release_page(paddr) {
                                    release_frame(paddr);
                                }
                            }
                            l3_index += 1;
                        }
                        release_frame(l3);
                    }
                    l2_index += 1;
                }
                release_frame(l2);
            }
            l1_index += 1;
        }
        release_frame(l1);
    }
    asid_release(l0);
    release_frame(l0);
}
