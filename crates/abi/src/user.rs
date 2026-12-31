//! User virtual-address layout shared by the kernel and future user ABI code.
//!
//! The layout is deliberately fixed (no ASLR) for M2. The first and last page
//! of each process window are guard pages and must never be mapped. See
//! ADR-0011 for the cross-architecture rationale and the M2 32-bit direct-map
//! limitation.

/// User mapping granularity.
pub const USER_PAGE_SIZE: u64 = 4096;

/// Size of one process's user window (1 GiB on both 32-bit and 64-bit targets).
pub const USER_WINDOW_SIZE: u64 = 1 << 30;

/// 64-bit user window base (1 TiB), safely above the 4 GiB kernel direct map.
pub const USER_SPACE_BASE_64: u64 = 0x0000_0100_0000_0000;
/// Exclusive end of the 64-bit user window.
pub const USER_SPACE_END_64: u64 = USER_SPACE_BASE_64 + USER_WINDOW_SIZE;

/// 32-bit user window base (3 GiB). The 3-4 GiB range is reserved for user
/// mappings; the M2 32-bit kernel direct map is restricted to below 3 GiB.
pub const USER_SPACE_BASE_32: u64 = 0xC000_0000;
/// Exclusive end of the 32-bit user window (4 GiB).
pub const USER_SPACE_END_32: u64 = USER_SPACE_BASE_32 + USER_WINDOW_SIZE;

/// Offset of the first user code page, leaving the window-base guard page
/// unmapped.
pub const USER_CODE_OFFSET: u64 = USER_PAGE_SIZE;

/// Test-loader code address on 64-bit targets.
pub const USER_CODE_64: u64 = USER_SPACE_BASE_64 + USER_CODE_OFFSET;
/// Test-loader code address on 32-bit targets.
pub const USER_CODE_32: u64 = USER_SPACE_BASE_32 + USER_CODE_OFFSET;

/// Fixed user virtual offset of the M3 shared-memory window (512 MiB above
/// the process window base). It is disjoint from the one-page ELF code area and
/// the stack at the top of the window.
pub const USER_SHARED_OFFSET: u64 = 1 << 29;
/// Shared-memory window base on 64-bit targets.
pub const USER_SHARED_BASE_64: u64 = USER_SPACE_BASE_64 + USER_SHARED_OFFSET;
/// Shared-memory window base on 32-bit targets.
pub const USER_SHARED_BASE_32: u64 = USER_SPACE_BASE_32 + USER_SHARED_OFFSET;
/// Maximum pages in one M3 shared-memory object.
pub const USER_SHARED_PAGES_MAX: u64 = 4;

/// Fixed user virtual offset of the anonymous-mapping window (384 MiB above
/// the process window base). Anonymous mappings are append-only and disjoint
/// from the DMA, surface, shared and device windows.
pub const USER_ANON_OFFSET: u64 = 3 << 27;
/// Anonymous-mapping window base on 64-bit targets.
pub const USER_ANON_BASE_64: u64 = USER_SPACE_BASE_64 + USER_ANON_OFFSET;
/// Anonymous-mapping window base on 32-bit targets.
pub const USER_ANON_BASE_32: u64 = USER_SPACE_BASE_32 + USER_ANON_OFFSET;
/// Maximum total anonymous pages per process (1 MiB).
pub const USER_ANON_PAGES_MAX: u64 = 256;

/// Fixed user virtual offset of the M4a DMA-window mapping area (128 MiB above
/// the process window base). One DMA buffer may be mapped here per process.
pub const USER_DMA_OFFSET: u64 = 1 << 27;
/// DMA-window base on 64-bit targets.
pub const USER_DMA_BASE_64: u64 = USER_SPACE_BASE_64 + USER_DMA_OFFSET;
/// DMA-window base on 32-bit targets.
pub const USER_DMA_BASE_32: u64 = USER_SPACE_BASE_32 + USER_DMA_OFFSET;
/// Maximum pages in one DMA-window buffer (virtqueue/control pages).
pub const USER_DMA_PAGES_MAX: u64 = 64;

/// Fixed user virtual offset of the M4a surface-window mapping area (256 MiB
/// above the process window base). One surface buffer may be mapped here per
/// process.
pub const USER_SURFACE_OFFSET: u64 = 1 << 28;
/// Surface-window base on 64-bit targets.
pub const USER_SURFACE_BASE_64: u64 = USER_SPACE_BASE_64 + USER_SURFACE_OFFSET;
/// Surface-window base on 32-bit targets.
pub const USER_SURFACE_BASE_32: u64 = USER_SPACE_BASE_32 + USER_SURFACE_OFFSET;
/// Maximum pages in one surface buffer (512 pages = 2 MiB).
pub const USER_SURFACE_PAGES_MAX: u64 = 512;

/// Fixed user virtual offset of the M4a device-window mapping area (768 MiB
/// above the process window base). Each claimed device index owns a fixed
/// stride of pages; virtio-mmio uses one, virtio-pci uses up to eight for the
/// modern BAR. Device mappings are skipped by address-space teardown.
pub const USER_DEVICE_OFFSET: u64 = 3 << 28;
/// Device-window base on 64-bit targets.
pub const USER_DEVICE_BASE_64: u64 = USER_SPACE_BASE_64 + USER_DEVICE_OFFSET;
/// Device-window base on 32-bit targets.
pub const USER_DEVICE_BASE_32: u64 = USER_SPACE_BASE_32 + USER_DEVICE_OFFSET;
/// Device-window pages reserved per claimed device index.
pub const USER_DEVICE_STRIDE_PAGES: u64 = 8;
/// Maximum device MMIO mappings in one process (32 device slots x 8 pages).
pub const USER_DEVICE_PAGES_MAX: u64 = 256;

/// Top of the usable 64-bit user stack. This is the start of the top guard
/// page; mapped stack pages lie immediately below it.
pub const USER_STACK_TOP_64: u64 = USER_SPACE_END_64 - USER_PAGE_SIZE;
/// Number of mapped 64-bit user-stack pages below the top guard page.
/// The filesystem service needs more than one page with fatfs; all ELF tasks
/// get the same stack size so behaviour does not depend on the service.
pub const USER_STACK_PAGES_64: u64 = 32;
/// Top of the usable 32-bit user stack (0xFFFF_F000).
pub const USER_STACK_TOP_32: u64 = USER_SPACE_END_32 - USER_PAGE_SIZE;

/// Whether a 64-bit address is in the fixed shared-memory window.
pub const fn user_shared_page_64(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_SHARED_BASE_64
        && page < USER_SHARED_BASE_64 + USER_SHARED_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether a 32-bit address is in the fixed shared-memory window.
pub const fn user_shared_page_32(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_SHARED_BASE_32
        && page < USER_SHARED_BASE_32 + USER_SHARED_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether a 64-bit address is in the anonymous-mapping window.
pub const fn user_anon_page_64(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_ANON_BASE_64 && page < USER_ANON_BASE_64 + USER_ANON_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether a 32-bit address is in the anonymous-mapping window.
pub const fn user_anon_page_32(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_ANON_BASE_32 && page < USER_ANON_BASE_32 + USER_ANON_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether a 64-bit address is in the fixed DMA-window mapping area.
pub const fn user_dma_page_64(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_DMA_BASE_64 && page < USER_DMA_BASE_64 + USER_DMA_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether a 32-bit address is in the fixed DMA-window mapping area.
pub const fn user_dma_page_32(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_DMA_BASE_32 && page < USER_DMA_BASE_32 + USER_DMA_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether a 64-bit address is in the fixed surface-window mapping area.
pub const fn user_surface_page_64(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_SURFACE_BASE_64
        && page < USER_SURFACE_BASE_64 + USER_SURFACE_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether a 32-bit address is in the fixed surface-window mapping area.
pub const fn user_surface_page_32(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_SURFACE_BASE_32
        && page < USER_SURFACE_BASE_32 + USER_SURFACE_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether a 64-bit address is in the fixed device-window mapping area.
pub const fn user_device_page_64(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_DEVICE_BASE_64
        && page < USER_DEVICE_BASE_64 + USER_DEVICE_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether a 32-bit address is in the fixed device-window mapping area.
pub const fn user_device_page_32(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page >= USER_DEVICE_BASE_32
        && page < USER_DEVICE_BASE_32 + USER_DEVICE_PAGES_MAX * USER_PAGE_SIZE
}

/// Whether `address` falls in a 64-bit user-window guard page.
pub const fn user_guard_page_64(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page == USER_SPACE_BASE_64 || page == USER_SPACE_END_64 - USER_PAGE_SIZE
}

/// Whether `address` falls in a 32-bit user-window guard page.
pub const fn user_guard_page_32(address: u64) -> bool {
    let page = address & !(USER_PAGE_SIZE - 1);
    page == USER_SPACE_BASE_32 || page == USER_SPACE_END_32 - USER_PAGE_SIZE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_four_bit_window_is_one_gib_above_four_gib() {
        assert_eq!(USER_SPACE_BASE_64, 0x0000_0100_0000_0000);
        assert_eq!(USER_SPACE_END_64 - USER_SPACE_BASE_64, USER_WINDOW_SIZE);
        assert_eq!(USER_SPACE_BASE_64, 1u64 << 40);
        assert_eq!(USER_SPACE_END_64, (1u64 << 40) + (1u64 << 30));
    }

    #[test]
    fn thirty_two_bit_window_is_the_top_gib() {
        assert_eq!(USER_SPACE_BASE_32, 0xC000_0000);
        assert_eq!(USER_SPACE_END_32, 0x1_0000_0000);
        assert_eq!(USER_STACK_TOP_32, 0xFFFF_F000);
    }

    #[test]
    fn code_and_stack_are_inside_the_window_and_not_guards() {
        for (base, end, code, stack_top, guard) in [
            (
                USER_SPACE_BASE_64,
                USER_SPACE_END_64,
                USER_CODE_64,
                USER_STACK_TOP_64,
                user_guard_page_64 as fn(u64) -> bool,
            ),
            (
                USER_SPACE_BASE_32,
                USER_SPACE_END_32,
                USER_CODE_32,
                USER_STACK_TOP_32,
                user_guard_page_32 as fn(u64) -> bool,
            ),
        ] {
            assert!(code >= base + USER_PAGE_SIZE && code < end);
            assert!(stack_top > base && stack_top <= end - USER_PAGE_SIZE);
            assert!(!guard(code));
            assert!(!guard(stack_top - USER_PAGE_SIZE));
            assert!(guard(base));
            assert!(guard(end - USER_PAGE_SIZE));
        }
    }

    #[test]
    fn shared_window_is_inside_the_user_window_and_disjoint() {
        assert_eq!(USER_SHARED_BASE_64 - USER_SPACE_BASE_64, USER_SHARED_OFFSET);
        assert!(user_shared_page_64(USER_SHARED_BASE_64));
        assert!(user_shared_page_64(
            USER_SHARED_BASE_64 + (USER_SHARED_PAGES_MAX - 1) * USER_PAGE_SIZE + 123
        ));
        assert!(!user_shared_page_64(USER_SHARED_BASE_64 - 4096));
        assert!(!user_shared_page_64(
            USER_SHARED_BASE_64 + USER_SHARED_PAGES_MAX * USER_PAGE_SIZE
        ));
        assert!(user_shared_page_32(USER_SHARED_BASE_32));
    }

    #[test]
    fn device_window_is_inside_the_user_window_and_disjoint() {
        for (base, end, shared, device, page, guard) in [
            (
                USER_SPACE_BASE_64,
                USER_SPACE_END_64,
                USER_SHARED_BASE_64,
                USER_DEVICE_BASE_64,
                user_device_page_64 as fn(u64) -> bool,
                user_guard_page_64 as fn(u64) -> bool,
            ),
            (
                USER_SPACE_BASE_32,
                USER_SPACE_END_32,
                USER_SHARED_BASE_32,
                USER_DEVICE_BASE_32,
                user_device_page_32 as fn(u64) -> bool,
                user_guard_page_32 as fn(u64) -> bool,
            ),
        ] {
            assert!(base < device && device < end);
            assert!(device != shared);
            assert!(!page(device - USER_PAGE_SIZE));
            assert!(page(device));
            assert!(page(
                device + (USER_DEVICE_PAGES_MAX - 1) * USER_PAGE_SIZE + 123
            ));
            assert!(!page(device + USER_DEVICE_PAGES_MAX * USER_PAGE_SIZE));
            assert!(!guard(device));
        }
    }

    #[test]
    fn dma_and_surface_windows_are_inside_and_disjoint() {
        for (base, end, dma, surface, shared, device, dma_fn, surface_fn) in [
            (
                USER_SPACE_BASE_64,
                USER_SPACE_END_64,
                USER_DMA_BASE_64,
                USER_SURFACE_BASE_64,
                USER_SHARED_BASE_64,
                USER_DEVICE_BASE_64,
                user_dma_page_64 as fn(u64) -> bool,
                user_surface_page_64 as fn(u64) -> bool,
            ),
            (
                USER_SPACE_BASE_32,
                USER_SPACE_END_32,
                USER_DMA_BASE_32,
                USER_SURFACE_BASE_32,
                USER_SHARED_BASE_32,
                USER_DEVICE_BASE_32,
                user_dma_page_32 as fn(u64) -> bool,
                user_surface_page_32 as fn(u64) -> bool,
            ),
        ] {
            assert!(base < dma && dma < surface && surface < shared && shared < device);
            assert!(device < end);
            assert!(dma_fn(dma));
            assert!(surface_fn(surface));
            assert!(!dma_fn(surface));
            assert!(!surface_fn(dma));
            assert!(!dma_fn(dma + USER_DMA_PAGES_MAX * USER_PAGE_SIZE));
            assert!(!surface_fn(
                surface + USER_SURFACE_PAGES_MAX * USER_PAGE_SIZE
            ));
        }
    }

    #[test]
    fn anon_window_is_disjoint_from_other_windows() {
        for (base, end, anon, shared, device) in [
            (
                USER_SPACE_BASE_64,
                USER_SPACE_END_64,
                USER_ANON_BASE_64,
                USER_SHARED_BASE_64,
                USER_DEVICE_BASE_64,
            ),
            (
                USER_SPACE_BASE_32,
                USER_SPACE_END_32,
                USER_ANON_BASE_32,
                USER_SHARED_BASE_32,
                USER_DEVICE_BASE_32,
            ),
        ] {
            assert!(base < anon && anon < shared && shared < device && device < end);
        }
    }

    #[test]
    fn anon_window_helpers_match_each_architecture_base() {
        assert!(user_anon_page_64(USER_ANON_BASE_64));
        assert!(user_anon_page_64(
            USER_ANON_BASE_64 + (USER_ANON_PAGES_MAX - 1) * USER_PAGE_SIZE + 123
        ));
        assert!(!user_anon_page_64(USER_ANON_BASE_64 - USER_PAGE_SIZE));
        assert!(!user_anon_page_64(
            USER_ANON_BASE_64 + USER_ANON_PAGES_MAX * USER_PAGE_SIZE
        ));
        assert!(user_anon_page_32(USER_ANON_BASE_32));
        assert!(user_anon_page_32(
            USER_ANON_BASE_32 + (USER_ANON_PAGES_MAX - 1) * USER_PAGE_SIZE + 123
        ));
        assert!(!user_anon_page_32(USER_ANON_BASE_32 - USER_PAGE_SIZE));
        assert!(!user_anon_page_32(
            USER_ANON_BASE_32 + USER_ANON_PAGES_MAX * USER_PAGE_SIZE
        ));
    }

    #[test]
    fn guard_pages_cover_the_full_page_for_unaligned_addresses() {
        assert!(user_guard_page_64(USER_SPACE_BASE_64 + 123));
        assert!(user_guard_page_64(USER_SPACE_END_64 - 1));
        assert!(user_guard_page_32(USER_SPACE_BASE_32 + 4095));
        assert!(user_guard_page_32(USER_SPACE_END_32 - 1));
    }
}
