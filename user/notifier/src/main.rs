//! M3.2c3b notifier child: signals the bootstrapped notification and exits 7.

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
    let _ = rt::notification_signal(rt::BOOTSTRAP_CAP0, 0b101);
    rt::exit(7);
}
