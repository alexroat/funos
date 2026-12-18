//! M3.3b3 static child image: prints through the console endpoint when the
//! shell provides one, otherwise uses the legacy debug write path (the init
//! supervisor's pre-console spawn self-test), then exits with code 7.

#![no_std]
#![no_main]

use capax_runtime as rt;

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let message = match rt::output_message(b"capax-child: hello\n") {
        Some(message) => message,
        None => rt::exit(8),
    };
    loop {
        match rt::endpoint_send_blocking(rt::BOOTSTRAP_CAP0, &message) {
            Ok(()) => break,
            Err(rt::ERROR_WOULD_BLOCK) => continue,
            Err(_) => {
                let _ = rt::write(b"capax-child: hello\n");
                break;
            }
        }
    }
    rt::exit(7);
}
