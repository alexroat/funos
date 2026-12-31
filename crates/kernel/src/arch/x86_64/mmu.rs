//! x86_64 kernel page tables and W^X enforcement.
//!
//! The M1 bootstrap map is a 4 GiB identity map of writable, executable 2 MiB
//! pages. Once the boot information and frame allocator are available, this
//! module replaces it with a supervisor identity map which:
//!
//! * maps all 4 GiB of the allocator's physical window, non-executable;
//! * maps the first 2 MiB with 4 KiB pages so the kernel image can use
//!   page-granular permissions;
//! * maps kernel text/boot as RX, rodata as RO/NX, and data/BSS as RW/NX.
//!
//! User address spaces are a later M2 increment. Until then the kernel is the
//! only address space, but the mapping is already W^X and supervisor-only.

use core::arch::asm;
use core::arch::x86_64::__cpuid;
use core::sync::atomic::{AtomicU64, Ordering};

use capax_kernel_core::alloc::PAGE_SIZE;

#[cfg(feature = "user-smoke")]
use capax_abi::{
    user_device_page_64, user_guard_page_64, USER_PAGE_SIZE, USER_SPACE_BASE_64, USER_SPACE_END_64,
};
#[cfg(feature = "task-smoke")]
use capax_abi::{
    USER_DEVICE_BASE_64, USER_DEVICE_PAGES_MAX, USER_DEVICE_STRIDE_PAGES, USER_DMA_BASE_64,
    USER_DMA_PAGES_MAX, USER_SHARED_BASE_64, USER_SHARED_PAGES_MAX, USER_SURFACE_BASE_64,
    USER_SURFACE_PAGES_MAX,
};

const PAGE_SIZE_U64: u64 = PAGE_SIZE as u64;
const TWO_MIB: u64 = 2 * 1024 * 1024;
const ENTRIES_PER_TABLE: usize = 512;

const PTE_PRESENT: u64 = 1 << 0;
const PTE_WRITE: u64 = 1 << 1;
#[cfg(feature = "user-smoke")]
const PTE_USER: u64 = 1 << 2;
const PTE_HUGE: u64 = 1 << 7;
const PTE_NX: u64 = 1 << 63;
#[cfg(feature = "task-smoke")]
const PTE_PWT: u64 = 1 << 3;
#[cfg(feature = "task-smoke")]
const PTE_PCD: u64 = 1 << 4;
#[cfg(feature = "user-smoke")]
const PTE_ADDRESS_MASK: u64 = 0x000f_ffff_ffff_f000;

#[cfg(feature = "user-smoke")]
const USER_PML4_INDEX: usize = ((USER_SPACE_BASE_64 >> 39) & 0x1ff) as usize;
#[cfg(feature = "user-smoke")]
const MAX_PHYS_BYTES: u64 = 4 * 1024 * 1024 * 1024;

static KERNEL_ROOT: AtomicU64 = AtomicU64::new(0);

const CPUID_EXTENDED_MAX: u32 = 0x8000_0000;
const CPUID_EXTENDED_FEATURES: u32 = 0x8000_0001;
const CPUID_EXTENDED_NX: u32 = 1 << 20;

const MSR_EFER: u32 = 0xC000_0080;
const EFER_NXE: u64 = 1 << 11;

extern "C" {
    static __kernel_start: u8;
    static __text_end: u8;
    static __rodata_start: u8;
    static __rodata_end: u8;
    static __data_start: u8;
    static __kernel_end: u8;
}

fn nx_supported() -> bool {
    // SAFETY: CPUID is available on every x86_64 CPU and has no memory side
    // effects. The extended feature leaf must only be queried if the extended
    // maximum leaf says it exists.
    let max = unsafe { __cpuid(CPUID_EXTENDED_MAX) }.eax;
    if max < CPUID_EXTENDED_FEATURES {
        return false;
    }
    // SAFETY: same CPUID contract; leaf 0x8000_0001 is within the supported
    // extended range checked above.
    unsafe { __cpuid(CPUID_EXTENDED_FEATURES) }.edx & CPUID_EXTENDED_NX != 0
}

fn read_msr(msr: u32) -> u64 {
    let low: u32;
    let high: u32;
    // SAFETY: ring-0 MSR read in early kernel boot. RDMSR does not access
    // ordinary memory and preserves flags on the supported x86_64 CPUs.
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
    // SAFETY: ring-0 MSR write in early kernel boot; only documented EFER bits
    // are set by the caller.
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

fn enable_nx() {
    write_msr(MSR_EFER, read_msr(MSR_EFER) | EFER_NXE);
    if read_msr(MSR_EFER) & EFER_NXE == 0 {
        panic!("x86_64: failed to enable EFER.NXE");
    }
}

fn alloc_page() -> u64 {
    match crate::memory::alloc_zeroed_page() {
        Some(address) => address,
        None => panic!("x86_64: out of physical frames for kernel page tables"),
    }
}

fn write_entry(table: u64, index: usize, value: u64) {
    // SAFETY: every table is a page-aligned 4 KiB frame allocated for page
    // tables, index is checked by callers (<512), and the identity/direct map
    // keeps it reachable. Volatile stores prevent the compiler from reordering
    // them across the CR3 switch.
    unsafe {
        (table as *mut u64).add(index).write_volatile(value);
    }
}

fn read_entry(table: u64, index: usize) -> u64 {
    // SAFETY: same table/frame contract as write_entry; the entry is present
    // and the frame is mapped.
    unsafe { (table as *mut u64).add(index).read_volatile() }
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
        panic!("x86_64: kernel image exceeds the 2 MiB W^X bootstrap window");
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
        panic!("x86_64: empty W^X section");
    }
    let first_page = (align_down(start) / PAGE_SIZE_U64) as usize;
    let last_page = (align_up(end) / PAGE_SIZE_U64) as usize;
    let mut page = first_page;
    while page < last_page {
        let entry = read_entry(pt, page);
        if entry & PTE_PRESENT == 0 {
            panic!("x86_64: kernel page missing from W^X mapping");
        }
        let actual_writable = entry & PTE_WRITE != 0;
        let actual_executable = entry & PTE_NX == 0;
        if actual_writable != writable || actual_executable != executable {
            panic!("x86_64: kernel W^X self-check failed");
        }
        page += 1;
    }
}

fn link_addr(symbol: *const u8) -> u64 {
    symbol as u64
}

/// Replace the bootstrap page tables with the W^X supervisor mapping.
pub fn enable_kernel_wx() {
    if !nx_supported() {
        panic!("x86_64: CPU lacks NX; W^X cannot be enforced");
    }
    enable_nx();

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
        panic!("x86_64: kernel image exceeds the 2 MiB W^X bootstrap window");
    }
    if !(kernel_start <= text_end
        && text_end <= rodata_start
        && rodata_start <= rodata_end
        && rodata_end <= data_start
        && data_start <= kernel_end)
    {
        panic!("x86_64: unexpected kernel section order");
    }

    let pml4 = alloc_page();
    let pdpt = alloc_page();
    let mut page_directories = [0u64; 4];
    for directory in &mut page_directories {
        *directory = alloc_page();
    }
    let first_two_mib_pt = alloc_page();

    // 4 GiB identity/direct map: 2 MiB pages, supervisor, RW, NX.
    write_entry(pml4, 0, pdpt | PTE_PRESENT | PTE_WRITE);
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
    for directory in page_directories {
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

    // The first 2 MiB is split into 4 KiB pages so kernel sections can carry
    // distinct permissions. All pages default to RW/NX (the direct map view).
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

    // .boot and .text are executable but not writable; .rodata is read-only
    // and non-executable; .data through .bss is writable and non-executable.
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

    // Nothing in the kernel image may be both writable and executable. This
    // includes padding/note pages which retain the default RW/NX permissions.
    let first_kernel_page = (kernel_start / PAGE_SIZE_U64) as usize;
    let last_kernel_page = (align_up(kernel_end) / PAGE_SIZE_U64) as usize;
    let mut page = first_kernel_page;
    while page < last_kernel_page {
        let entry = read_entry(first_two_mib_pt, page);
        if entry & PTE_WRITE != 0 && entry & PTE_NX == 0 {
            panic!("x86_64: RWX kernel mapping detected");
        }
        page += 1;
    }

    // All large direct-map entries must be non-executable and writable.
    let mut directory_index = 0usize;
    while directory_index < page_directories.len() {
        let mut entry_index = 0usize;
        while entry_index < ENTRIES_PER_TABLE {
            if directory_index == 0 && entry_index == 0 {
                entry_index += 1;
                continue; // this entry points at first_two_mib_pt
            }
            let entry = read_entry(page_directories[directory_index], entry_index);
            let required = PTE_PRESENT | PTE_WRITE | PTE_HUGE | PTE_NX;
            if entry & required != required {
                panic!("x86_64: direct-map entry is not RW/NX");
            }
            entry_index += 1;
        }
        directory_index += 1;
    }

    KERNEL_ROOT.store(pml4, Ordering::Release);

    // Publish the new page-table writes before the CPU can observe them
    // through CR3. The full 4 KiB frames are already zeroed and populated.
    core::sync::atomic::fence(Ordering::SeqCst);
    // SAFETY: the new PML4 is fully populated; CR3 is loaded with a valid
    // physical root and the following code remains identity mapped. This
    // flushes non-global TLB entries from the bootstrap map.
    unsafe {
        asm!("mov cr3, {0}", in(reg) pml4, options(nostack, preserves_flags));
    }

    crate::console::print(format_args!("capax: mmu=wx\n"));
}

/// A private user address space. The root includes the supervisor kernel
/// mappings and a private user subtree in the architecture-defined PML4 slot.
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
        // The kernel root must not contain a user subtree; clear the slot so a
        // new process always starts with an empty private user branch.
        write_entry(root, USER_PML4_INDEX, 0);
        Some(UserAddressSpace { root })
    }

    pub fn root(&self) -> u64 {
        self.root
    }

    /// Map one 4 KiB user page. Guard pages, non-user addresses, overlapping
    /// mappings, and non-page-aligned arguments are rejected.
    pub fn map_page(&mut self, vaddr: u64, paddr: u64, writable: bool, executable: bool) -> bool {
        let mut flags = PTE_PRESENT | PTE_USER;
        if writable {
            flags |= PTE_WRITE;
        }
        if !executable {
            flags |= PTE_NX;
        }
        self.map_page_flags(vaddr, paddr, flags)
    }

    /// Map one device MMIO page with cache-disable attributes (PCD|PWT).
    #[cfg(feature = "task-smoke")]
    pub fn map_device_page(&mut self, vaddr: u64, paddr: u64, writable: bool) -> bool {
        let mut flags = PTE_PRESENT | PTE_USER | PTE_PCD | PTE_PWT | PTE_NX;
        if writable {
            flags |= PTE_WRITE;
        }
        self.map_page_flags_inner(vaddr, paddr, flags, true)
    }

    fn map_page_flags(&mut self, vaddr: u64, paddr: u64, flags: u64) -> bool {
        self.map_page_flags_inner(vaddr, paddr, flags, false)
    }

    fn map_page_flags_inner(
        &mut self,
        vaddr: u64,
        paddr: u64,
        flags: u64,
        allow_device_window: bool,
    ) -> bool {
        if vaddr < USER_SPACE_BASE_64
            || vaddr >= USER_SPACE_END_64
            || vaddr % USER_PAGE_SIZE != 0
            || paddr % USER_PAGE_SIZE != 0
            || paddr >= MAX_PHYS_BYTES
            || user_guard_page_64(vaddr)
            || (!allow_device_window && user_device_page_64(vaddr))
        {
            return false;
        }
        let pml4_index = ((vaddr >> 39) & 0x1ff) as usize;
        if pml4_index != USER_PML4_INDEX {
            return false;
        }
        let pdpt_index = ((vaddr >> 30) & 0x1ff) as usize;
        let pd_index = ((vaddr >> 21) & 0x1ff) as usize;
        let pt_index = ((vaddr >> 12) & 0x1ff) as usize;

        let mut table = self.root;
        let indices = [pml4_index, pdpt_index, pd_index];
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
        let leaf = read_entry(table, pt_index);
        if leaf & PTE_PRESENT != 0 {
            return false;
        }
        write_entry(table, pt_index, paddr | flags);
        true
    }

    /// Remove one 4 KiB user page mapping.
    #[cfg(feature = "task-smoke")]
    pub fn unmap_page(&mut self, vaddr: u64) -> bool {
        if vaddr < USER_SPACE_BASE_64
            || vaddr >= USER_SPACE_END_64
            || vaddr % USER_PAGE_SIZE != 0
            || user_guard_page_64(vaddr)
        {
            return false;
        }
        let mut table = self.root;
        let levels = [
            ((vaddr >> 39) & 0x1ff) as usize,
            ((vaddr >> 30) & 0x1ff) as usize,
            ((vaddr >> 21) & 0x1ff) as usize,
        ];
        for level in levels {
            let entry = read_entry(table, level);
            if entry & PTE_PRESENT == 0 || entry & PTE_USER == 0 || entry & PTE_HUGE != 0 {
                return false;
            }
            table = entry & PTE_ADDRESS_MASK;
        }
        let index = ((vaddr >> 12) & 0x1ff) as usize;
        let leaf = read_entry(table, index);
        if leaf & PTE_PRESENT == 0 || leaf & PTE_USER == 0 {
            return false;
        }
        write_entry(table, index, 0);
        true
    }

    /// True when the page is present, user-accessible, and mapped as a 4 KiB
    /// page in this address space.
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

#[cfg(feature = "task-smoke")]
fn reload_user_tlb() {
    let root = current_root();
    // SAFETY: reloading CR3 with the active user root invalidates cached user
    // translations; the supervisor kernel mappings remain present.
    unsafe { asm!("mov cr3, {0}", in(reg) root, options(nostack, preserves_flags)) };
}

#[cfg(feature = "task-smoke")]
pub(crate) fn unmap_user_anon_pages_current(_base: u64, _pages: usize) -> bool {
    false
}

#[cfg(feature = "task-smoke")]
pub(crate) fn protect_user_anon_pages_current(_base: u64, _pages: usize, _writable: bool) -> bool {
    false
}

#[cfg(feature = "task-smoke")]
pub(crate) fn map_user_anon_pages_current(_frames: &[u64], _base: u64, _writable: bool) -> bool {
    false
}

#[cfg(feature = "task-smoke")]
pub(crate) fn map_user_shared_pages_current(frames: &[u64], writable: bool) -> bool {
    if frames.is_empty() || frames.len() > USER_SHARED_PAGES_MAX as usize {
        return false;
    }
    let root = current_root();
    if root == 0 {
        return false;
    }
    let mut aspace = UserAddressSpace { root };
    let mut index = 0usize;
    while index < frames.len() {
        let vaddr = USER_SHARED_BASE_64 + (index as u64) * USER_PAGE_SIZE;
        if !aspace.map_page(vaddr, frames[index], writable, false) {
            reload_user_tlb();
            return false;
        }
        index += 1;
    }
    reload_user_tlb();
    true
}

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
    let mut aspace = UserAddressSpace { root };
    let mut index = 0usize;
    while index < pages {
        if aspace.page_present(window + (index as u64) * PAGE_SIZE_U64) {
            return false;
        }
        index += 1;
    }
    let mut mapped = 0usize;
    while mapped < pages {
        let vaddr = window + (mapped as u64) * PAGE_SIZE_U64;
        let paddr = base + (mapped as u64) * PAGE_SIZE_U64;
        if !aspace.map_page(vaddr, paddr, writable, false) {
            let mut rollback = 0usize;
            while rollback < mapped {
                let _ = aspace.unmap_page(window + (rollback as u64) * PAGE_SIZE_U64);
                rollback += 1;
            }
            reload_user_tlb();
            return false;
        }
        mapped += 1;
    }
    reload_user_tlb();
    true
}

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
    let mut aspace = UserAddressSpace { root };
    let mut page = 0usize;
    while page < pages {
        let vaddr = slot + (page as u64) * PAGE_SIZE_U64;
        if !aspace.map_device_page(vaddr, paddr + (page as u64) * PAGE_SIZE_U64, writable) {
            let mut rollback = 0usize;
            while rollback < page {
                let _ = aspace.unmap_page(slot + (rollback as u64) * PAGE_SIZE_U64);
                rollback += 1;
            }
            reload_user_tlb();
            return false;
        }
        page += 1;
    }
    reload_user_tlb();
    true
}

#[cfg(feature = "user-smoke")]
fn user_page_present(root: u64, vaddr: u64) -> bool {
    if vaddr < USER_SPACE_BASE_64
        || vaddr >= USER_SPACE_END_64
        || user_guard_page_64(vaddr)
        || user_device_page_64(vaddr)
    {
        return false;
    }
    let mut table = root;
    let levels = [
        ((vaddr >> 39) & 0x1ff) as usize,
        ((vaddr >> 30) & 0x1ff) as usize,
        ((vaddr >> 21) & 0x1ff) as usize,
    ];
    let mut depth = 0usize;
    while depth < levels.len() {
        let entry = read_entry(table, levels[depth]);
        if entry & PTE_PRESENT == 0 || entry & PTE_USER == 0 || entry & PTE_HUGE != 0 {
            return false;
        }
        table = entry & PTE_ADDRESS_MASK;
        depth += 1;
    }
    let leaf = read_entry(table, ((vaddr >> 12) & 0x1ff) as usize);
    leaf & PTE_PRESENT != 0 && leaf & PTE_USER != 0
}

#[cfg(feature = "smp-sched-smoke")]
pub(crate) fn tlb_current_root() -> usize {
    current_root() as usize
}

#[cfg(feature = "user-smoke")]
fn current_root() -> u64 {
    let root: u64;
    // SAFETY: reading CR3 is a privileged but side-effect-free operation.
    unsafe {
        asm!(
            "mov {0}, cr3",
            out(reg) root,
            options(nomem, nostack, preserves_flags),
        );
    }
    root & !(USER_PAGE_SIZE - 1)
}

/// Physical address of the shared W^X kernel PML4.
pub fn kernel_root_physical() -> u64 {
    KERNEL_ROOT.load(Ordering::Acquire)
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
    // user pages; the current kernel code/stack remain mapped. A CR3 write
    // without PCID also invalidates the TLB.
    unsafe {
        asm!("mov cr3, {0}", in(reg) root, options(nostack, preserves_flags));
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
    {
        return false;
    }
    let mut table = root as u64;
    let levels = [
        ((vaddr >> 39) & 0x1ff) as usize,
        ((vaddr >> 30) & 0x1ff) as usize,
        ((vaddr >> 21) & 0x1ff) as usize,
    ];
    for level in levels {
        let entry = read_entry(table, level);
        if entry & PTE_PRESENT == 0 || entry & PTE_USER == 0 || entry & PTE_HUGE != 0 {
            return false;
        }
        table = entry & PTE_ADDRESS_MASK;
    }
    let index = ((vaddr >> 12) & 0x1ff) as usize;
    let leaf = read_entry(table, index);
    if leaf & PTE_PRESENT == 0 || leaf & PTE_USER == 0 {
        return false;
    }
    write_entry(table, index, 0);
    true
}

/// Invalidate the local TLB for a modified mapping. M2 is single-CPU; the
/// cross-CPU IPI part of a real shootdown belongs to the M3.5 SMP gate.
#[cfg(feature = "sched-smoke")]
pub(crate) fn tlb_shootdown(root: usize, vaddr: usize, length: usize) -> bool {
    if length == 0 || current_root() != root as u64 {
        return false;
    }
    let mut va = vaddr & !(USER_PAGE_SIZE as usize - 1);
    let end = va.saturating_add(length);
    while va < end {
        // SAFETY: INVLPG is a privileged instruction invalidating one page entry.
        unsafe {
            asm!("invlpg [{0}]", in(reg) va, options(nostack, preserves_flags));
        }
        va += USER_PAGE_SIZE as usize;
    }
    true
}

#[cfg(all(feature = "user-smoke", feature = "task-smoke"))]
fn user_page_writable(root: u64, vaddr: u64) -> bool {
    if !user_page_present(root, vaddr) {
        return false;
    }
    let mut table = root;
    let levels = [
        ((vaddr >> 39) & 0x1ff) as usize,
        ((vaddr >> 30) & 0x1ff) as usize,
        ((vaddr >> 21) & 0x1ff) as usize,
    ];
    let mut depth = 0usize;
    while depth < levels.len() {
        let entry = read_entry(table, levels[depth]);
        if entry & PTE_PRESENT == 0 || entry & PTE_USER == 0 || entry & PTE_HUGE != 0 {
            return false;
        }
        table = entry & PTE_ADDRESS_MASK;
        depth += 1;
    }
    let leaf = read_entry(table, ((vaddr >> 12) & 0x1ff) as usize);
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
    // SAFETY: every page in the range was verified present, user-accessible,
    // and inside the user window; kernel page tables cannot change concurrently
    // in the current single-threaded M2 test path.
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

/// Release every user leaf frame/page table below the private PML4 slot and the
/// root table itself. Kernel PML4 entries are copied shared mappings and are
/// intentionally left untouched.
#[cfg(feature = "task-smoke")]
pub(crate) fn destroy_user_address_space(root: usize) {
    if root == 0 {
        return;
    }
    let pml4 = root as u64;
    let pdpt_entry = read_entry(pml4, USER_PML4_INDEX);
    if pdpt_entry & PTE_PRESENT != 0 && pdpt_entry & PTE_USER != 0 && pdpt_entry & PTE_HUGE == 0 {
        let pdpt = pdpt_entry & PTE_ADDRESS_MASK;
        let mut pdpt_index = 0usize;
        while pdpt_index < ENTRIES_PER_TABLE {
            let pd_entry = read_entry(pdpt, pdpt_index);
            if pd_entry & PTE_PRESENT != 0 && pd_entry & PTE_USER != 0 && pd_entry & PTE_HUGE == 0 {
                let pd = pd_entry & PTE_ADDRESS_MASK;
                let mut pd_index = 0usize;
                while pd_index < ENTRIES_PER_TABLE {
                    let pt_entry = read_entry(pd, pd_index);
                    if pt_entry & PTE_PRESENT != 0
                        && pt_entry & PTE_USER != 0
                        && pt_entry & PTE_HUGE == 0
                    {
                        let pt = pt_entry & PTE_ADDRESS_MASK;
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
            pdpt_index += 1;
        }
        release_frame(pdpt);
    }
    release_frame(pml4);
}
