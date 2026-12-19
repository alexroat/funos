//! Physical frame allocator for the M2 kernel core.
//!
//! The first version uses a fixed bitmap covering up to 4 GiB of physical
//! address space and 4 KiB frames. It is deliberately independent of any
//! architecture or virtual-memory layout so it can be unit-tested on the host.
//! The bitmap lives in BSS when the kernel embeds the allocator; this crate
//! does not allocate on its own.
#![forbid(unsafe_code)]

use capax_abi::{BootInfo, MemoryKind};

pub const PAGE_SIZE: usize = 4096;
pub const PAGE_SIZE_U64: u64 = PAGE_SIZE as u64;
pub const MAX_PHYS_BYTES: u64 = 4 * 1024 * 1024 * 1024;
pub const MAX_FRAMES: usize = (MAX_PHYS_BYTES / PAGE_SIZE_U64) as usize;
const BITMAP_WORDS: usize = MAX_FRAMES / 64;
const FRAMES_PER_WORD: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame(u64);

impl Frame {
    pub const fn from_addr(address: u64) -> Option<Frame> {
        if address % PAGE_SIZE_U64 != 0 || address >= MAX_PHYS_BYTES {
            None
        } else {
            Some(Frame(address))
        }
    }

    pub const fn addr(self) -> u64 {
        self.0
    }

    pub const fn number(self) -> usize {
        (self.0 / PAGE_SIZE_U64) as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameError {
    NotInitialized,
    InvalidFrame,
    AlreadyFree,
}

pub struct FrameAllocator {
    // `new` must be usable in a const static. An all-zero initial image lands
    // in .bss (not .data); init() marks everything used before freeing usable
    // ranges.
    bitmap: [u64; BITMAP_WORDS],
    free_frames: usize,
    next_hint: usize,
    initialized: bool,
}

impl FrameAllocator {
    pub const fn new() -> FrameAllocator {
        FrameAllocator {
            bitmap: [0; BITMAP_WORDS],
            free_frames: 0,
            next_hint: 0,
            initialized: false,
        }
    }

    /// Reset the allocator from the BootInfo memory map. Every frame starts
    /// reserved; only page-aligned interiors of `Usable` regions become free.
    pub fn init(&mut self, info: &BootInfo) {
        self.bitmap.fill(u64::MAX);
        self.free_frames = 0;
        self.next_hint = 0;
        self.initialized = true;
        for region in info.memory() {
            if matches!(region.kind, MemoryKind::Usable) {
                self.release_usable_range(region.base, region.len);
            }
        }
    }

    /// Mark all frames overlapping `[base, base + len)` as reserved.
    /// Returns the number of frames that changed from free to reserved.
    pub fn reserve_range(&mut self, base: u64, len: u64) -> usize {
        if len == 0 || base >= MAX_PHYS_BYTES {
            return 0;
        }
        let end = base.saturating_add(len);
        let start = align_down(base, PAGE_SIZE_U64);
        let end = align_up_u64(end, PAGE_SIZE_U64)
            .unwrap_or(MAX_PHYS_BYTES)
            .min(MAX_PHYS_BYTES);
        if start >= end {
            return 0;
        }
        let first = (start / PAGE_SIZE_U64) as usize;
        let last = (end / PAGE_SIZE_U64) as usize;
        let mut reserved = 0usize;
        for frame in first..last {
            if self.mark_used(frame) {
                reserved += 1;
            }
        }
        reserved
    }

    pub fn alloc_frame(&mut self) -> Option<Frame> {
        if !self.initialized || self.free_frames == 0 {
            return None;
        }
        let start_word = self.next_hint / FRAMES_PER_WORD;
        for step in 0..BITMAP_WORDS {
            let word_index = (start_word + step) % BITMAP_WORDS;
            let word = self.bitmap[word_index];
            if word == u64::MAX {
                continue;
            }
            let bit = (!word).trailing_zeros() as usize;
            let frame_index = word_index * FRAMES_PER_WORD + bit;
            if frame_index >= MAX_FRAMES {
                continue;
            }
            self.bitmap[word_index] = word | (1u64 << bit);
            self.free_frames -= 1;
            self.next_hint = (frame_index + 1) % MAX_FRAMES;
            return Some(Frame((frame_index as u64) * PAGE_SIZE_U64));
        }
        None
    }

    /// Allocate `count` physically contiguous frames with the first frame
    /// aligned to `align` frames (both are frame counts, not addresses).
    ///
    /// This is used for translation-table roots that hardware requires to be
    /// physically contiguous and aligned (for example the 16 KiB ARMv7
    /// first-level table with TTBCR.N = 0). DMA/IOMMU users can build on the
    /// same primitive later.
    pub fn alloc_contiguous_aligned(&mut self, count: usize, align: usize) -> Option<Frame> {
        if !self.initialized
            || count == 0
            || align == 0
            || !align.is_power_of_two()
            || self.free_frames < count
        {
            return None;
        }
        let mut start = 0usize;
        while start.saturating_add(count) <= MAX_FRAMES {
            let mut offset = 0usize;
            let mut all_free = true;
            while offset < count {
                let frame = start + offset;
                if self.bitmap[frame / FRAMES_PER_WORD] & (1u64 << (frame % FRAMES_PER_WORD)) != 0 {
                    all_free = false;
                    break;
                }
                offset += 1;
            }
            if all_free {
                let mut offset = 0usize;
                while offset < count {
                    if !self.mark_used(start + offset) {
                        // Unreachable while the allocator lock is held and the
                        // run was checked above; fail closed if invariants ever
                        // diverge.
                        return None;
                    }
                    offset += 1;
                }
                return Some(Frame((start as u64) * PAGE_SIZE_U64));
            }
            start += align;
        }
        None
    }

    pub fn free_frame(&mut self, frame: Frame) -> Result<(), FrameError> {
        if !self.initialized {
            return Err(FrameError::NotInitialized);
        }
        let index = frame.number();
        if index >= MAX_FRAMES {
            return Err(FrameError::InvalidFrame);
        }
        if !self.mark_free(index) {
            return Err(FrameError::AlreadyFree);
        }
        self.next_hint = core::cmp::min(self.next_hint, index);
        Ok(())
    }

    pub fn free_frames(&self) -> usize {
        self.free_frames
    }

    fn release_usable_range(&mut self, base: u64, len: u64) {
        if len == 0 {
            return;
        }
        let end = base.saturating_add(len).min(MAX_PHYS_BYTES);
        let start = match align_up_u64(base, PAGE_SIZE_U64) {
            Some(value) => value,
            None => return,
        };
        let end = align_down(end, PAGE_SIZE_U64);
        if start >= end || start >= MAX_PHYS_BYTES {
            return;
        }
        let first = (start / PAGE_SIZE_U64) as usize;
        let last = (end / PAGE_SIZE_U64) as usize;
        for frame in first..last {
            self.mark_free(frame);
        }
    }

    fn mark_used(&mut self, index: usize) -> bool {
        let word_index = index / FRAMES_PER_WORD;
        let bit = 1u64 << (index % FRAMES_PER_WORD);
        if self.bitmap[word_index] & bit != 0 {
            return false;
        }
        self.bitmap[word_index] |= bit;
        self.free_frames -= 1;
        true
    }

    fn mark_free(&mut self, index: usize) -> bool {
        let word_index = index / FRAMES_PER_WORD;
        let bit = 1u64 << (index % FRAMES_PER_WORD);
        if self.bitmap[word_index] & bit == 0 {
            return false;
        }
        self.bitmap[word_index] &= !bit;
        self.free_frames += 1;
        true
    }
}

fn align_down(value: u64, align: u64) -> u64 {
    value & !(align - 1)
}

fn align_up_u64(value: u64, align: u64) -> Option<u64> {
    value.checked_add(align - 1).map(|v| v & !(align - 1))
}

impl Default for FrameAllocator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capax_abi::{Arch, BootProtocol, MemoryRegion};

    fn boot_info(regions: &[(u64, u64, MemoryKind)]) -> BootInfo {
        let mut info = BootInfo::new(Arch::X86_64, BootProtocol::Multiboot2);
        for &(base, len, kind) in regions {
            assert!(info.push_memory(MemoryRegion::new(base, len, kind)));
        }
        info
    }

    #[test]
    fn only_usable_regions_are_free() {
        let info = boot_info(&[
            (0x0010_0000, 0x0000_4000, MemoryKind::Usable),
            (0x0010_4000, 0x0000_4000, MemoryKind::Reserved),
            (0x0020_0000, 0x0000_4000, MemoryKind::Bad),
        ]);
        let mut allocator = FrameAllocator::new();
        allocator.init(&info);
        assert_eq!(allocator.free_frames(), 4);

        let first = allocator.alloc_frame().expect("usable frame");
        assert_eq!(first.addr(), 0x0010_0000);
        assert_eq!(first.number(), 0x100);
    }

    #[test]
    fn allocations_never_come_from_reserved_or_out_of_range_memory() {
        let info = boot_info(&[(0x1000_0000, 0x2000, MemoryKind::Reserved)]);
        let mut allocator = FrameAllocator::new();
        allocator.init(&info);
        assert!(allocator.alloc_frame().is_none());
        assert_eq!(allocator.free_frames(), 0);
    }

    #[test]
    fn allocation_and_free_round_trip() {
        let info = boot_info(&[(0x0010_0000, 0x4000, MemoryKind::Usable)]);
        let mut allocator = FrameAllocator::new();
        allocator.init(&info);

        let a = allocator.alloc_frame().expect("frame a");
        let b = allocator.alloc_frame().expect("frame b");
        let c = allocator.alloc_frame().expect("frame c");
        let d = allocator.alloc_frame().expect("frame d");
        assert!(allocator.alloc_frame().is_none());
        assert_eq!(allocator.free_frames(), 0);

        allocator.free_frame(b).expect("free b");
        assert_eq!(allocator.free_frame(b), Err(FrameError::AlreadyFree));
        assert_eq!(allocator.free_frames(), 1);
        let again = allocator.alloc_frame().expect("reallocated frame");
        assert_eq!(again, b);
        assert_ne!(again, a);
        assert_ne!(again, c);
        assert_ne!(again, d);
    }

    #[test]
    fn reserving_a_range_rounds_to_overlapping_frames() {
        let info = boot_info(&[(0x0010_0000, 0x4000, MemoryKind::Usable)]);
        let mut allocator = FrameAllocator::new();
        allocator.init(&info);

        assert_eq!(allocator.reserve_range(0x0010_0fff, 2), 2);
        assert_eq!(allocator.free_frames(), 2);
        let next = allocator.alloc_frame().expect("frame after reservation");
        assert_eq!(next.addr(), 0x0010_2000);
    }

    #[test]
    fn memory_above_the_physical_cap_is_ignored() {
        let info = boot_info(&[
            (MAX_PHYS_BYTES - 0x2000, 0x4000, MemoryKind::Usable),
            (MAX_PHYS_BYTES, 0x4000, MemoryKind::Usable),
        ]);
        let mut allocator = FrameAllocator::new();
        allocator.init(&info);
        assert_eq!(allocator.free_frames(), 2);
        assert!(allocator.alloc_frame().is_some());
        assert!(allocator.alloc_frame().is_some());
        assert!(allocator.alloc_frame().is_none());
    }

    #[test]
    fn overlapping_usable_regions_are_not_double_counted() {
        let info = boot_info(&[
            (0x0020_0000, 0x4000, MemoryKind::Usable),
            (0x0020_2000, 0x4000, MemoryKind::Usable),
        ]);
        let mut allocator = FrameAllocator::new();
        allocator.init(&info);
        assert_eq!(allocator.free_frames(), 6);
    }

    #[test]
    fn uninitialized_allocator_fails_closed() {
        let mut allocator = FrameAllocator::new();
        assert!(allocator.alloc_frame().is_none());
        let frame = Frame::from_addr(PAGE_SIZE_U64).expect("valid aligned frame");
        assert_eq!(allocator.free_frame(frame), Err(FrameError::NotInitialized));
    }
    #[test]
    fn contiguous_alignment_is_respected() {
        let info = boot_info(&[(0x0010_0000, 0x0004_0000, MemoryKind::Usable)]);
        let mut allocator = FrameAllocator::new();
        allocator.init(&info);
        assert_eq!(allocator.reserve_range(0x0010_0000, 0x1000), 1);
        let frame = allocator
            .alloc_contiguous_aligned(2, 4)
            .expect("aligned contiguous frames");
        assert_eq!(frame.addr(), 0x0010_4000);
        assert_eq!(allocator.free_frames(), 64 - 1 - 2);
    }

    #[test]
    fn contiguous_allocation_rejects_impossible_alignment() {
        let info = boot_info(&[(0x0010_1000, 0x2000, MemoryKind::Usable)]);
        let mut allocator = FrameAllocator::new();
        allocator.init(&info);
        assert!(allocator.alloc_contiguous_aligned(2, 4).is_none());
        assert!(allocator.alloc_contiguous_aligned(0, 1).is_none());
        assert!(allocator.alloc_contiguous_aligned(1, 3).is_none());
        assert_eq!(allocator.free_frames(), 2);
    }
}
