//! Kernel memory-management bootstrap.
//!
//! M2.1 installs the physical frame allocator only. Page tables and the
//! user/kernel virtual-memory layout are built on top of it in later M2
//! increments.

use funos_abi::BootInfo;
use funos_kernel_core::alloc::FrameAllocator;

use crate::sync::IrqLock;

static FRAME_ALLOCATOR: IrqLock<FrameAllocator> = IrqLock::new(FrameAllocator::new());

extern "C" {
    static __kernel_start: u8;
    static __kernel_end: u8;
}

/// Reserve bootloader/kernel-owned memory and open the frame pool.
///
/// The first 1 MiB is kept reserved as a safety margin for firmware/bootloader
/// data. The kernel image covers its BSS, including the allocator itself and
/// the boot stack. Boot modules and the DTB are kept for later M2/M3 work.
pub fn init(info: &BootInfo) -> usize {
    let mut frames = FRAME_ALLOCATOR.lock();
    frames.init(info);

    // SAFETY: these linker-provided symbols are addresses, not objects; no
    // reference to their (unsized) contents is created.
    let kernel_start = unsafe { core::ptr::addr_of!(__kernel_start) } as u64;
    // SAFETY: same linker-symbol address contract as above.
    let kernel_end = unsafe { core::ptr::addr_of!(__kernel_end) } as u64;

    frames.reserve_range(0, 1 << 20);
    frames.reserve_range(kernel_start, kernel_end.saturating_sub(kernel_start));

    // H618 keeps TF-A, U-Boot and the boot data in the first 2 MiB below the
    // kernel link address. The DTB may report the whole DRAM range as usable,
    // so reserve that area explicitly before any frame is handed out.
    #[cfg(all(target_arch = "aarch64", feature = "board-h618"))]
    frames.reserve_range(
        crate::platform::allwinner_h618::RAM_BASE as u64,
        crate::platform::allwinner_h618::BOOT_AREA_SIZE,
    );

    // ADR-0011: on 32-bit targets the 3-4 GiB virtual range is reserved for
    // per-process user mappings. The identity/direct map therefore cannot use
    // physical frames from that range, so keep them out of the allocator.
    #[cfg(target_pointer_width = "32")]
    frames.reserve_range(
        funos_abi::USER_SPACE_BASE_32,
        (1u64 << 32) - funos_abi::USER_SPACE_BASE_32,
    );

    if let Some(dtb) = info.dtb {
        frames.reserve_range(dtb.address, dtb.len);
    }
    for module in info.modules() {
        frames.reserve_range(module.start, module.len);
    }

    let free = frames.free_frames();
    crate::console::print(format_args!("funos: frames free={}\n", free));
    free
}

/// Allocate one zeroed 4 KiB physical frame and return its physical address.
///
/// The kernel currently identity/direct-maps physical memory, so the returned
/// address is usable for page-table writes. The frame remains owned by the
/// allocator until explicitly freed.
///
/// All architectures use page tables from M2.2 onward.
#[cfg(feature = "task-smoke")]
pub fn free_frame_count() -> usize {
    FRAME_ALLOCATOR.lock().free_frames()
}

pub fn alloc_zeroed_page() -> Option<u64> {
    let frame = {
        let mut frames = FRAME_ALLOCATOR.lock();
        frames.alloc_frame()?
    };
    let address = frame.addr();
    // SAFETY: the frame was just reserved by the allocator and physical memory
    // is identity/direct mapped for the kernel. No other CPU or task owns it.
    unsafe {
        core::ptr::write_bytes(
            (address as usize) as *mut u8,
            0,
            funos_kernel_core::alloc::PAGE_SIZE,
        );
    }
    Some(address)
}

/// Allocate `count` contiguous, zeroed frames for a kernel stack or other
/// object whose virtual identity mapping must be physically contiguous.
#[cfg(all(
    feature = "sched-smoke",
    any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "arm",
        target_arch = "aarch64"
    )
))]
pub fn alloc_zeroed_pages(count: usize) -> Option<u64> {
    let frame = {
        let mut frames = FRAME_ALLOCATOR.lock();
        frames.alloc_contiguous_aligned(count, 1)?
    };
    let address = frame.addr();
    let bytes = count.checked_mul(funos_kernel_core::alloc::PAGE_SIZE)?;
    // SAFETY: the frames were just reserved by the allocator as one contiguous
    // run and are identity mapped for the kernel. No other owner exists.
    unsafe {
        core::ptr::write_bytes((address as usize) as *mut u8, 0, bytes);
    }
    Some(address)
}

/// Allocate `count` contiguous, aligned, zeroed frames for a translation-table
/// root that hardware requires to be physically contiguous and aligned (for
/// example, the 16 KiB ARMv7 first-level table with TTBCR.N = 0).
#[cfg(target_arch = "arm")]
pub fn alloc_zeroed_pages_aligned(count: usize, align_frames: usize) -> Option<u64> {
    let frame = {
        let mut frames = FRAME_ALLOCATOR.lock();
        frames.alloc_contiguous_aligned(count, align_frames)?
    };
    let address = frame.addr();
    let bytes = count.checked_mul(funos_kernel_core::alloc::PAGE_SIZE)?;
    // SAFETY: the frames were just reserved by the allocator as one contiguous
    // run and physical memory is identity mapped before the MMU is enabled. No
    // other CPU or task owns them.
    unsafe {
        core::ptr::write_bytes((address as usize) as *mut u8, 0, bytes);
    }
    Some(address)
}
/// Return a contiguous run of zeroed pages to the frame allocator.
///
/// The current kernel callers pass the base of a `THREAD_STACK_PAGES` kernel
/// stack. Frames are freed individually so the run does not need to remain a
/// single contiguous allocation after teardown.
#[cfg(all(
    feature = "sched-smoke",
    any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "arm",
        target_arch = "aarch64"
    )
))]
pub fn free_zeroed_pages(base: u64, count: usize) {
    let mut frames = FRAME_ALLOCATOR.lock();
    let page_size = funos_kernel_core::alloc::PAGE_SIZE as u64;
    for index in 0..count {
        let address = base.saturating_add((index as u64).saturating_mul(page_size));
        if let Some(frame) = funos_kernel_core::alloc::Frame::from_addr(address) {
            let _ = frames.free_frame(frame);
        }
    }
}
