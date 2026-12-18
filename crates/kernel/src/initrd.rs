//! Kernel view of the initrd boot module.
//!
//! The boot loader gives the kernel one reserved module. M3 uses it as a
//! validated archive of static user ELF images (see `capax_kernel_core::initrd`)
//! and exposes named images to spawn.

use core::sync::atomic::{AtomicUsize, Ordering};

static START: AtomicUsize = AtomicUsize::new(0);
static LEN: AtomicUsize = AtomicUsize::new(0);

/// Validate and remember the initrd module. BootInfo/memory init reserve the
/// module range for the lifetime of the kernel.
pub fn init(start: u64, len: u64) -> bool {
    if start == 0 || len == 0 || len > usize::MAX as u64 {
        return false;
    }
    // SAFETY: the boot handoff supplies a reserved identity-mapped module.
    let bytes = unsafe { core::slice::from_raw_parts(start as *const u8, len as usize) };
    if capax_kernel_core::initrd::Initrd::parse(bytes).is_err() {
        return false;
    }
    START.store(start as usize, Ordering::Release);
    LEN.store(len as usize, Ordering::Release);
    true
}

pub fn find(name: &[u8]) -> Option<&'static [u8]> {
    let start = START.load(Ordering::Acquire);
    let len = LEN.load(Ordering::Acquire);
    if start == 0 || len == 0 {
        return None;
    }
    // SAFETY: the module is reserved and immutable after boot.
    let bytes = unsafe { core::slice::from_raw_parts(start as *const u8, len) };
    capax_kernel_core::initrd::find(bytes, name)
}
