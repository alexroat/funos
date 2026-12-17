//! x86_32 PAE page tables and W^X enforcement.
//!
//! The M1 kernel runs with paging disabled and a flat identity view. This
//! module installs a 32-bit PAE mapping with NX enabled:
//!
//! * a supervisor 3 GiB identity map using 2 MiB pages, non-executable;
//! * the first 2 MiB split into 4 KiB pages for page-granular kernel
//!   permissions;
//! * kernel boot/text RX, rodata RO/NX, data/BSS RW/NX;
//! * the top 1 GiB (3-4 GiB) left for a per-process user mapping.
//!
//! PAE plus NX is a hard requirement of the x86_32 target. The QEMU test CPU is
//! therefore `qemu64` (a 64-bit-capable CPU running the 32-bit kernel) rather
//! than an early 32-bit-only model without NX.

use core::arch::asm;
use core::arch::x86::__cpuid;
use core::sync::atomic::{AtomicU32, Ordering};

use funos_kernel_core::alloc::PAGE_SIZE;

#[cfg(feature = "user-smoke")]
use funos_abi::{user_guard_page_32, USER_PAGE_SIZE, USER_SPACE_BASE_32, USER_SPACE_END_32};

const PAGE_SIZE_U64: u64 = PAGE_SIZE as u64;
const TWO_MIB: u64 = 2 * 1024 * 1024;
const ENTRIES_PER_TABLE: usize = 512;

const PTE_PRESENT: u64 = 1 << 0;
const PTE_WRITE: u64 = 1 << 1;
#[cfg(feature = "user-smoke")]
const PTE_USER: u64 = 1 << 2;
const PTE_HUGE: u64 = 1 << 7;
const PTE_NX: u64 = 1 << 63;
const PTE_ADDRESS_MASK: u64 = 0x000f_ffff_ffff_f000;

#[cfg(feature = "user-smoke")]
const USER_PDPT_INDEX: usize = ((USER_SPACE_BASE_32 >> 30) & 0x3) as usize;
#[cfg(feature = "user-smoke")]
const MAX_PHYS_BYTES: u64 = 1u64 << 32;

static KERNEL_ROOT: AtomicU32 = AtomicU32::new(0);

const CPUID_BASIC_FEATURES: u32 = 1;
const CPUID_PAE: u32 = 1 << 6;
const CPUID_EXTENDED_MAX: u32 = 0x8000_0000;
const CPUID_EXTENDED_FEATURES: u32 = 0x8000_0001;
const CPUID_EXTENDED_NX: u32 = 1 << 20;

const MSR_EFER: u32 = 0xC000_0080;
const EFER_NXE: u64 = 1 << 11;

const CR0_WP: u32 = 1 << 16;
const CR0_PG: u32 = 1 << 31;
const CR4_PSE: u32 = 1 << 4;
const CR4_PAE: u32 = 1 << 5;

extern "C" {
    static __kernel_start: u8;
    static __text_end: u8;
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __data_start: u8;
    static __kernel_end: u8;
}

fn pae_nx_supported() -> bool {
    // SAFETY: CPUID is available on the target CPUs and has no memory side
    // effects. Basic leaf 1 always exists; extended leaf 0x8000_0001 is only
    // queried after checking the maximum extended leaf.
    let basic = unsafe { __cpuid(CPUID_BASIC_FEATURES) }.edx;
    // SAFETY: same CPUID contract.
    let max = unsafe { __cpuid(CPUID_EXTENDED_MAX) }.eax;
    if max < CPUID_EXTENDED_FEATURES {
        return false;
    }
    // SAFETY: verified against the extended maximum above.
    let extended = unsafe { __cpuid(CPUID_EXTENDED_FEATURES) }.edx;
    basic & CPUID_PAE != 0 && extended & CPUID_EXTENDED_NX != 0
}

fn read_msr(msr: u32) -> u64 {
    let low: u32;
    let high: u32;
    // SAFETY: ring-0 MSR read in kernel boot; RDMSR does not touch ordinary
    // memory.
    unsafe {
        asm!(
            "rdmsr",
            in("ecx") msr,
            out("eax") low,
            out("edx") high,
            options(nomem, nostack, preserves_flags),
        );
    }
    ((high as u64) << 32) | low as u64
}

fn write_msr(msr: u32, value: u64) {
    // SAFETY: ring-0 EFER update in kernel boot; caller sets only NXE.
    unsafe {
        asm!(
            "wrmsr",
            in("ecx") msr,
            in("eax") value as u32,
            in("edx") (value >> 32) as u32,
            options(nomem, nostack, preserves_flags),
        );
    }
}

fn read_cr0() -> u32 {
    let value: u32;
    // SAFETY: privileged control-register read in kernel boot.
    unsafe {
        asm!("mov {0}, cr0", out(reg) value, options(nostack, preserves_flags));
    }
    value
}

fn write_cr0(value: u32) {
    // SAFETY: paging is enabled only after the new tables are complete; the
    // value is built from the current CR0 with PG/WP added.
    unsafe {
        asm!("mov cr0, {0}", in(reg) value, options(nostack, preserves_flags));
    }
}

fn read_cr4() -> u32 {
    let value: u32;
    // SAFETY: privileged control-register read in kernel boot.
    unsafe {
        asm!("mov {0}, cr4", out(reg) value, options(nostack, preserves_flags));
    }
    value
}

fn write_cr4(value: u32) {
    // SAFETY: sets PSE and PAE for the PAE mapping and 2 MiB pages.
    unsafe {
        asm!("mov cr4, {0}", in(reg) value, options(nostack, preserves_flags));
    }
}

fn enable_pae_nx() {
    write_cr4(read_cr4() | CR4_PAE | CR4_PSE);
    write_msr(MSR_EFER, read_msr(MSR_EFER) | EFER_NXE);
    if read_msr(MSR_EFER) & EFER_NXE == 0 {
        panic!("x86_32: failed to enable EFER.NXE");
    }
}

fn alloc_page() -> u64 {
    match crate::memory::alloc_zeroed_page() {
        Some(address) => address,
        None => panic!("x86_32: out of physical frames for kernel page tables"),
    }
}

fn write_entry(table: u64, index: usize, value: u64) {
    // SAFETY: tables are page-aligned 4 KiB frames allocated for page tables;
    // callers keep index < 512. The physical window is below 4 GiB, so the
    // usize cast is intentional on this 32-bit target. Volatile stores order
    // page-table updates before the CR3 switch.
    unsafe {
        ((table as usize) as *mut u64)
            .add(index)
            .write_volatile(value);
    }
}

fn read_entry(table: u64, index: usize) -> u64 {
    // SAFETY: same table contract as write_entry.
    unsafe { ((table as usize) as *mut u64).add(index).read_volatile() }
}

fn align_up(value: u64) -> u64 {
    (value + PAGE_SIZE_U64 - 1) & !(PAGE_SIZE_U64 - 1)
}

fn align_down(value: u64) -> u64 {
    value & !(PAGE_SIZE_U64 - 1)
}

fn map_range_4k(pt: u64, start: u64, end: u64, flags: u64) {
    if end <= start {
        return;
    }
    let first_page = (align_down(start) / PAGE_SIZE_U64) as usize;
    let last_page = (align_up(end) / PAGE_SIZE_U64) as usize;
    if last_page > ENTRIES_PER_TABLE {
        panic!("x86_32: kernel image exceeds the 2 MiB W^X bootstrap window");
    }
    let mut page = first_page;
    while page < last_page {
        let address = (page as u64) * PAGE_SIZE_U64;
        write_entry(pt, page, address | flags);
        page += 1;
    }
}

fn check_range(pt: u64, start: u64, end: u64, writable: bool, executable: bool) {
    if end <= start {
        panic!("x86_32: empty W^X section");
    }
    let first_page = (align_down(start) / PAGE_SIZE_U64) as usize;
    let last_page = (align_up(end) / PAGE_SIZE_U64) as usize;
    let mut page = first_page;
    while page < last_page {
        let entry = read_entry(pt, page);
        if entry & PTE_PRESENT == 0 {
            panic!("x86_32: kernel page missing from W^X mapping");
        }
        let actual_writable = entry & PTE_WRITE != 0;
        let actual_executable = entry & PTE_NX == 0;
        if actual_writable != writable || actual_executable != executable {
            panic!("x86_32: kernel W^X self-check failed");
        }
        page += 1;
    }
}

fn link_addr(symbol: *const u8) -> u64 {
    symbol as u64
}

/// Replace the flat, paging-off boot view with a W^X PAE mapping.
pub fn enable_kernel_wx() {
    if !pae_nx_supported() {
        panic!("x86_32: CPU lacks PAE or NX; W^X cannot be enforced");
    }
    enable_pae_nx();

    // SAFETY: linker symbols are addresses; no reference to their contents is
    // created, and the linker script page-aligns the relevant output sections.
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

    if kernel_end > TWO_MIB {
        panic!("x86_32: kernel image exceeds the 2 MiB W^X bootstrap window");
    }
    if !(kernel_start <= text_end
        && text_end <= rodata_start
        && rodata_start <= rodata_end
        && rodata_end <= data_start
        && data_start <= kernel_end)
    {
        panic!("x86_32: unexpected kernel section order");
    }

    let pdpt = alloc_page();
    let mut page_directories = [0u64; 3];
    for directory in &mut page_directories {
        *directory = alloc_page();
    }
    let first_two_mib_pt = alloc_page();

    let mut pd_index = 0usize;
    while pd_index < page_directories.len() {
        write_entry(
            pdpt,
            pd_index,
            page_directories[pd_index] | PTE_PRESENT | PTE_WRITE,
        );
        pd_index += 1;
    }

    let mut physical = 0u64;
    for &directory in page_directories.iter() {
        let mut index = 0usize;
        while index < ENTRIES_PER_TABLE {
            write_entry(
                directory,
                index,
                physical | PTE_PRESENT | PTE_WRITE | PTE_HUGE | PTE_NX,
            );
            physical += TWO_MIB;
            index += 1;
        }
    }

    write_entry(
        page_directories[0],
        0,
        first_two_mib_pt | PTE_PRESENT | PTE_WRITE,
    );
    let mut index = 0usize;
    while index < ENTRIES_PER_TABLE {
        let address = (index as u64) * PAGE_SIZE_U64;
        write_entry(
            first_two_mib_pt,
            index,
            address | PTE_PRESENT | PTE_WRITE | PTE_NX,
        );
        index += 1;
    }

    map_range_4k(first_two_mib_pt, kernel_start, text_end, PTE_PRESENT);
    map_range_4k(
        first_two_mib_pt,
        rodata_start,
        rodata_end,
        PTE_PRESENT | PTE_NX,
    );
    map_range_4k(
        first_two_mib_pt,
        data_start,
        kernel_end,
        PTE_PRESENT | PTE_WRITE | PTE_NX,
    );

    check_range(first_two_mib_pt, kernel_start, text_end, false, true);
    check_range(first_two_mib_pt, rodata_start, rodata_end, false, false);
    check_range(first_two_mib_pt, data_start, kernel_end, true, false);

    let first_kernel_page = (kernel_start / PAGE_SIZE_U64) as usize;
    let last_kernel_page = (align_up(kernel_end) / PAGE_SIZE_U64) as usize;
    let mut page = first_kernel_page;
    while page < last_kernel_page {
        let entry = read_entry(first_two_mib_pt, page);
        if entry & PTE_WRITE != 0 && entry & PTE_NX == 0 {
            panic!("x86_32: RWX kernel mapping detected");
        }
        page += 1;
    }

    let mut directory_index = 0usize;
    while directory_index < page_directories.len() {
        let mut entry_index = 0usize;
        while entry_index < ENTRIES_PER_TABLE {
            if directory_index == 0 && entry_index == 0 {
                entry_index += 1;
                continue; // entry points at first_two_mib_pt
            }
            let entry = read_entry(page_directories[directory_index], entry_index);
            let required = PTE_PRESENT | PTE_WRITE | PTE_HUGE | PTE_NX;
            if entry & required != required {
                panic!("x86_32: direct-map entry is not RW/NX");
            }
            entry_index += 1;
        }
        directory_index += 1;
    }

    KERNEL_ROOT.store(pdpt as u32, Ordering::Release);

    // Publish the new page-table writes before the CPU can observe them
    // through CR3. The full 4 KiB frames are already zeroed and populated.
    core::sync::atomic::fence(Ordering::SeqCst);
    // SAFETY: all page-table entries are populated and the kernel remains
    // identity mapped. CR0.PG transitions from no paging to the new PAE root;
    // CR0.WP enforces read-only pages for supervisor writes.
    unsafe {
        asm!("mov cr3, {0}", in(reg) pdpt as u32, options(nostack, preserves_flags));
        write_cr0(read_cr0() | CR0_PG | CR0_WP);
    }

    crate::console::print(format_args!("funos: mmu=wx\n"));
}

/// Map the LAPIC MMIO page into the supervisor-only low fixmap window at
/// virtual 0xF0000. User address spaces share this lower page table and keep
/// the mapping.
pub fn map_lapic_fixmap() -> bool {
    const LAPIC_FIXMAP_VADDR: u32 = 0x000f_0000;
    const LAPIC_PHYS: u64 = 0xfee0_0000;
    let root = KERNEL_ROOT.load(Ordering::Acquire) as u64;
    if root == 0 {
        return false;
    }
    let pd = read_entry(root, 0) & PTE_ADDRESS_MASK;
    let pt = read_entry(pd, 0) & PTE_ADDRESS_MASK;
    if pt == 0 {
        return false;
    }
    write_entry(
        pt,
        (LAPIC_FIXMAP_VADDR >> 12) as usize,
        LAPIC_PHYS | PTE_PRESENT | PTE_WRITE | PTE_NX,
    );
    // SAFETY: invalidate the old identity translation for the fixmap page.
    unsafe {
        asm!(
            "invlpg [{0}]",
            in(reg) LAPIC_FIXMAP_VADDR,
            options(nostack, preserves_flags),
        );
    }
    true
}

/// Enable PAE/NX and paging on a secondary CPU using the shared kernel root.
pub fn enable_secondary_cpu() {
    let root = KERNEL_ROOT.load(Ordering::Acquire);
    if root == 0 {
        crate::arch::halt_forever();
    }
    enable_pae_nx();
    // SAFETY: the shared kernel root is fully populated and all current
    // code/stack addresses are identity mapped. Paging is off on entry.
    unsafe {
        asm!("mov cr3, {0}", in(reg) root, options(nostack, preserves_flags));
        write_cr0(read_cr0() | CR0_PG | CR0_WP);
    }
}

/// A private user address space. The PAE root keeps the supervisor kernel
/// mappings in PDPT entries 0-2 and owns a private user page directory in
/// PDPT entry 3 (the 3-4 GiB window).
#[cfg(feature = "user-smoke")]
pub struct UserAddressSpace {
    root: u64,
}

#[cfg(feature = "user-smoke")]
impl UserAddressSpace {
    pub fn new() -> Option<UserAddressSpace> {
        let kernel_root = KERNEL_ROOT.load(Ordering::Acquire) as u64;
        if kernel_root == 0 {
            return None;
        }
        let root = alloc_page();
        let mut index = 0usize;
        while index < 4 {
            write_entry(root, index, read_entry(kernel_root, index));
            index += 1;
        }
        write_entry(root, USER_PDPT_INDEX, 0);
        Some(UserAddressSpace { root })
    }

    pub fn root(&self) -> u64 {
        self.root
    }

    /// Map one 4 KiB user page in the private 3-4 GiB window.
    pub fn map_page(&mut self, vaddr: u64, paddr: u64, writable: bool, executable: bool) -> bool {
        if vaddr < USER_SPACE_BASE_32
            || vaddr >= USER_SPACE_END_32
            || vaddr % USER_PAGE_SIZE != 0
            || paddr % USER_PAGE_SIZE != 0
            || paddr >= MAX_PHYS_BYTES
            || user_guard_page_32(vaddr)
            || ((vaddr >> 30) & 0x3) as usize != USER_PDPT_INDEX
        {
            return false;
        }
        let pd_index = ((vaddr >> 21) & 0x1ff) as usize;
        let pt_index = ((vaddr >> 12) & 0x1ff) as usize;

        let page_directory = match next_user_table(self.root, USER_PDPT_INDEX) {
            Some(table) => table,
            None => return false,
        };
        let page_table = match next_user_table(page_directory, pd_index) {
            Some(table) => table,
            None => return false,
        };
        if read_entry(page_table, pt_index) & PTE_PRESENT != 0 {
            return false;
        }
        let mut flags = PTE_PRESENT | PTE_USER;
        if writable {
            flags |= PTE_WRITE;
        }
        if !executable {
            flags |= PTE_NX;
        }
        write_entry(page_table, pt_index, paddr | flags);
        true
    }

    pub fn page_present(&self, vaddr: u64) -> bool {
        user_page_present(self.root, vaddr)
    }
}

#[cfg(feature = "user-smoke")]
fn next_user_table(table: u64, index: usize) -> Option<u64> {
    let entry = read_entry(table, index);
    if entry & PTE_PRESENT == 0 {
        let next = alloc_page();
        write_entry(table, index, next | PTE_PRESENT | PTE_WRITE | PTE_USER);
        return Some(next);
    }
    if entry & PTE_USER == 0 || entry & PTE_HUGE != 0 {
        return None;
    }
    Some(entry & PTE_ADDRESS_MASK)
}

#[cfg(feature = "user-smoke")]
fn user_page_present(root: u64, vaddr: u64) -> bool {
    if vaddr < USER_SPACE_BASE_32
        || vaddr >= USER_SPACE_END_32
        || user_guard_page_32(vaddr)
        || ((vaddr >> 30) & 0x3) as usize != USER_PDPT_INDEX
    {
        return false;
    }
    let pdpt_entry = read_entry(root, USER_PDPT_INDEX);
    if pdpt_entry & PTE_PRESENT == 0 || pdpt_entry & PTE_USER == 0 {
        return false;
    }
    let page_directory = pdpt_entry & PTE_ADDRESS_MASK;
    let pd_index = ((vaddr >> 21) & 0x1ff) as usize;
    let pd_entry = read_entry(page_directory, pd_index);
    if pd_entry & PTE_PRESENT == 0 || pd_entry & PTE_USER == 0 || pd_entry & PTE_HUGE != 0 {
        return false;
    }
    let page_table = pd_entry & PTE_ADDRESS_MASK;
    let leaf = read_entry(page_table, ((vaddr >> 12) & 0x1ff) as usize);
    leaf & PTE_PRESENT != 0 && leaf & PTE_USER != 0
}

#[cfg(feature = "smp-sched-smoke")]
pub(crate) fn tlb_current_root() -> usize {
    current_root() as usize
}

#[cfg(feature = "user-smoke")]
fn current_root() -> u64 {
    let root: u32;
    // SAFETY: reading CR3 is a privileged, side-effect-free operation.
    unsafe {
        asm!(
            "mov {0}, cr3",
            out(reg) root,
            options(nomem, nostack, preserves_flags),
        );
    }
    (root & !(USER_PAGE_SIZE as u32 - 1)) as u64
}

#[cfg(feature = "task-smoke")]
pub(crate) fn kernel_root() -> u32 {
    KERNEL_ROOT.load(Ordering::Acquire)
}

#[cfg(feature = "task-smoke")]
pub(crate) fn switch_root(root: u32) {
    if current_root() == root as u64 {
        return;
    }
    // SAFETY: the target root maps the shared supervisor kernel and the proc's
    // user pages; the current kernel code/stack remain mapped. A CR3 write
    // also invalidates the TLB.
    unsafe {
        asm!("mov cr3, {0}", in(reg) root, options(nostack, preserves_flags));
    }
}

#[cfg(feature = "task-tlb-smoke")]
pub(crate) fn unmap_user_page(root: usize, vaddr: usize) -> bool {
    let vaddr = vaddr as u64;
    if vaddr < USER_SPACE_BASE_32
        || vaddr >= USER_SPACE_END_32
        || vaddr % USER_PAGE_SIZE != 0
        || user_guard_page_32(vaddr)
        || ((vaddr >> 30) & 0x3) as usize != USER_PDPT_INDEX
    {
        return false;
    }
    let pdpt_entry = read_entry(root as u64, USER_PDPT_INDEX);
    if pdpt_entry & PTE_PRESENT == 0 || pdpt_entry & PTE_USER == 0 {
        return false;
    }
    let page_directory = pdpt_entry & PTE_ADDRESS_MASK;
    let pd_index = ((vaddr >> 21) & 0x1ff) as usize;
    let pd_entry = read_entry(page_directory, pd_index);
    if pd_entry & PTE_PRESENT == 0 || pd_entry & PTE_USER == 0 || pd_entry & PTE_HUGE != 0 {
        return false;
    }
    let page_table = pd_entry & PTE_ADDRESS_MASK;
    let index = ((vaddr >> 12) & 0x1ff) as usize;
    let leaf = read_entry(page_table, index);
    if leaf & PTE_PRESENT == 0 || leaf & PTE_USER == 0 {
        return false;
    }
    write_entry(page_table, index, 0);
    true
}

/// Invalidate the local TLB for a modified mapping. M2 is single-CPU; the
/// cross-CPU IPI part of a real shootdown belongs to the M3.5 SMP gate.
#[cfg(feature = "sched-smoke")]
pub(crate) fn tlb_shootdown(root: usize, vaddr: usize, length: usize) -> bool {
    if length == 0 || current_root() != root as u64 {
        return false;
    }
    let mut va = (vaddr & !(USER_PAGE_SIZE as usize - 1)) as u32;
    let pages = (length + USER_PAGE_SIZE as usize - 1) / USER_PAGE_SIZE as usize;
    for _ in 0..pages {
        // SAFETY: INVLPG is a privileged instruction invalidating one page entry.
        unsafe {
            asm!("invlpg [{0}]", in(reg) va, options(nostack, preserves_flags));
        }
        va = va.wrapping_add(USER_PAGE_SIZE as u32);
    }
    true
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn user_page_writable(root: u64, vaddr: u64) -> bool {
    if !user_page_present(root, vaddr) {
        return false;
    }
    let pdpt_entry = read_entry(root, USER_PDPT_INDEX);
    if pdpt_entry & PTE_PRESENT == 0 || pdpt_entry & PTE_USER == 0 {
        return false;
    }
    let page_directory = pdpt_entry & PTE_ADDRESS_MASK;
    let pd_entry = read_entry(page_directory, ((vaddr >> 21) & 0x1ff) as usize);
    if pd_entry & PTE_PRESENT == 0 || pd_entry & PTE_USER == 0 || pd_entry & PTE_HUGE != 0 {
        return false;
    }
    let page_table = pd_entry & PTE_ADDRESS_MASK;
    let leaf = read_entry(page_table, ((vaddr >> 12) & 0x1ff) as usize);
    leaf & PTE_PRESENT != 0 && leaf & PTE_USER != 0 && leaf & PTE_WRITE != 0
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
    if src < USER_SPACE_BASE_32 || end > USER_SPACE_END_32 {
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
    // user window. The kernel's direct mapping makes the copy addressable.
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
    if dst < USER_SPACE_BASE_32 || end > USER_SPACE_END_32 {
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
    if dst < USER_SPACE_BASE_32 || end > USER_SPACE_END_32 {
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
    let pdpt = root as u64;
    let pdpt_entry = read_entry(pdpt, USER_PDPT_INDEX);
    if pdpt_entry & PTE_PRESENT != 0 && pdpt_entry & PTE_USER != 0 && pdpt_entry & PTE_HUGE == 0 {
        let pd = pdpt_entry & PTE_ADDRESS_MASK;
        let mut pd_index = 0usize;
        while pd_index < ENTRIES_PER_TABLE {
            let pd_entry = read_entry(pd, pd_index);
            if pd_entry & PTE_PRESENT != 0 && pd_entry & PTE_USER != 0 && pd_entry & PTE_HUGE == 0 {
                let pt = pd_entry & PTE_ADDRESS_MASK;
                let mut pt_index = 0usize;
                while pt_index < ENTRIES_PER_TABLE {
                    let leaf = read_entry(pt, pt_index);
                    if leaf & PTE_PRESENT != 0 {
                        release_frame(leaf & PTE_ADDRESS_MASK);
                    }
                    pt_index += 1;
                }
                release_frame(pt);
            }
            pd_index += 1;
        }
        release_frame(pd);
    }
    release_frame(pdpt);
}
