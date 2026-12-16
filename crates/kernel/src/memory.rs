//! Kernel memory-management bootstrap.
//!
//! M2.1 installs the physical frame allocator only. Page tables and the
//! user/kernel virtual-memory layout are built on top of it in later M2
//! increments.

use funos_abi::BootInfo;
use funos_kernel_core::alloc::FrameAllocator;
use funos_kernel_core::sync::SpinLock;

static FRAME_ALLOCATOR: SpinLock<FrameAllocator> = SpinLock::new(FrameAllocator::new());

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
