//! M3.3b4 shared-memory child: maps the bootstrapped SharedMemory capability,
//! writes the shared-page magic, and exits 7.

#![no_std]
#![no_main]

use funos_runtime as rt;

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let address = match rt::shared_map(rt::BOOTSTRAP_CAP0) {
        Ok(address) => address,
        Err(_) => rt::exit(8),
    };
    // SAFETY: shared_map returns the fixed writable shared-memory page.
    unsafe {
        core::ptr::write_volatile(address as *mut u64, rt::SHARED_TEST_MAGIC);
    }
    rt::exit(7);
}
