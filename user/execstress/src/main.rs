//! M3.5f2d exec-stress image: print a start marker, replace this image with the
//! static `child` ELF from the initrd, and let the child exit with code 7.

#![no_std]
#![no_main]

use funos_runtime as rt;

static START: &[u8] = b"funos-execstress: start\n";
static FAILED: &[u8] = b"funos-execstress: exec failed\n";

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let _ = rt::write(START);
    if rt::exec(b"child").is_err() {
        let _ = rt::write(FAILED);
    }
    rt::exit(1)
}
