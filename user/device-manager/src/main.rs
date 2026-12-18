//! User-space device allocation manager.
//!
//! The service owns the DeviceDirectory capability, performs the exclusive
//! claim for each device, and transfers Device capabilities to init over the
//! bootstrap endpoint. Init retains device probing, mapping, and class policy;
//! this split keeps the directory/claim authority out of the supervisor.

#![no_std]
#![no_main]

use capax_runtime as rt;

static START: &[u8] = b"capax-dmanager: start\n";
static FAILED: &[u8] = b"capax-dmanager: failed\n";
static READY: &[u8] = b"capax-dmanager: ready\n";

fn fail() -> ! {
    let _ = rt::write(FAILED);
    rt::exit(1)
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let _ = rt::write(START);
    let requests = rt::BOOTSTRAP_CAP0;
    let replies = rt::BOOTSTRAP_CAP1;
    let directory_message = match rt::endpoint_recv_cap_blocking(requests) {
        Ok(received)
            if received.message.tag == rt::MSG_DEVICE_MANAGER_DIRECTORY
                && received.capability != 0 =>
        {
            received
        }
        _ => fail(),
    };
    let directory = directory_message.capability;
    let count = match rt::device_count(directory) {
        Ok(count) => count,
        Err(_) => fail(),
    };
    let mut count_message = rt::Message::new(rt::MSG_DEVICE_MANAGER_COUNT);
    count_message.words[0] = count;
    count_message.len = 1;
    if rt::endpoint_send_blocking(replies, &count_message).is_err() {
        fail();
    }
    let mut index = 0u32;
    while index < count {
        let device = match rt::device_claim(directory, index) {
            Ok(handle) => handle,
            Err(_) => fail(),
        };
        let mut message = rt::Message::new(rt::MSG_DEVICE_MANAGER_DEVICE);
        message.words[0] = index;
        message.len = 1;
        if rt::endpoint_send_cap_blocking(replies, &message, device).is_err() {
            fail();
        }
        index += 1;
    }
    let _ = rt::write(READY);
    rt::exit(0)
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
