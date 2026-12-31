//! Minimal user-space console service.
//!
//! It owns serial input/output and exposes two bootstrapped endpoints:
//! cap0 receives shell output to write, cap1 sends received input bytes to the
//! shell.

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
    let _ = rt::write(b"capax-console: ready\n");
    let mut pending: Option<u8> = None;
    loop {
        let mut worked = false;
        if pending.is_none() {
            match rt::console_read() {
                Ok(byte) => pending = Some(byte),
                Err(rt::ERROR_WOULD_BLOCK) => {}
                Err(_) => {}
            }
        }
        if let Some(byte) = pending {
            worked = true;
            let message = rt::input_message(byte);
            match rt::endpoint_send(rt::BOOTSTRAP_CAP1, &message) {
                Ok(()) => pending = None,
                Err(rt::ERROR_WOULD_BLOCK) => {}
                Err(_) => pending = None,
            }
        }
        if let Ok(message) = rt::endpoint_recv(rt::BOOTSTRAP_CAP0) {
            worked = true;
            let mut buffer = [0u8; 52];
            let count = rt::output_bytes(&message, &mut buffer);
            if count > 0 {
                let _ = rt::write(&buffer[..count]);
            }
        }
        if !worked {
            let _ = rt::sleep_millis(1);
        }
    }
}
