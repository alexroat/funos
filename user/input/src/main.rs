//! M4a.5 user-space virtio-input keyboard service.
//!
//! The init device manager hands this process the keyboard Device capability
//! and an event endpoint. The service owns the keyboard MMIO/IRQ/event queue,
//! prints raw events for the headless transcript, and forwards raw events on
//! the endpoint for the terminal service. Key-to-text mapping belongs in the
//! terminal service, not here.

#![no_std]
#![no_main]

use funos_runtime as rt;
use funos_virtio::{Buffer as VirtioBuffer, Mmio, MultiQueue};

static START: &[u8] = b"funos-input: start\n";
static MAPPED: &[u8] = b"funos-input: device mapped\n";
static MMIO_OK: &[u8] = b"funos-input: virtio mmio ok\n";
static QUEUE_OK: &[u8] = b"funos-input: queue ok\n";
static READY: &[u8] = b"funos-input: ready\n";
static IRQ_OK: &[u8] = b"funos-input: irq ok\n";
static KEY_PREFIX: &[u8] = b"funos-input: key type=";
static CODE_PREFIX: &[u8] = b" code=";
static VALUE_PREFIX: &[u8] = b" value=";
static FAILED: &[u8] = b"funos-input: failed\n";

const INPUT_DEVICE_ID: u32 = 18;
const QUEUE_NUM: u16 = 8;
const QUEUE_PAGES: u32 = 4;
const DESC_OFFSET: u64 = 0;
const AVAIL_OFFSET: u64 = 0x1000;
const USED_OFFSET: u64 = 0x2000;
const EVENT_OFFSET: u64 = 0x3000;
const EVENT_BYTES: u32 = 64;
const EVENT_COUNT: u16 = 8;
const EV_KEY: u16 = 1;

fn send_bytes(bytes: &[u8]) {
    let _ = rt::write(bytes);
}

fn print_u32(mut value: u32) {
    let mut digits = [0u8; 10];
    let mut index = digits.len();
    loop {
        index -= 1;
        digits[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    send_bytes(&digits[index..]);
}

fn fail() -> ! {
    send_bytes(FAILED);
    rt::exit(1)
}

fn read_u16(address: u64, offset: u64) -> u16 {
    // SAFETY: the device writes the event buffer.
    unsafe { ((address + offset) as *const u16).read_volatile() }
}

fn read_u32(address: u64, offset: u64) -> u32 {
    // SAFETY: the device writes the event buffer.
    unsafe { ((address + offset) as *const u32).read_volatile() }
}

fn print_key(kind: u16, code: u16, value: u32) {
    send_bytes(KEY_PREFIX);
    print_u32(kind as u32);
    send_bytes(CODE_PREFIX);
    print_u32(code as u32);
    send_bytes(VALUE_PREFIX);
    print_u32(value);
    send_bytes(b"\n");
}

fn send_event(endpoint: u32, kind: u16, code: u16, value: u32) {
    let message = rt::input_event_message(kind, code, value);
    let _ = rt::endpoint_send_blocking(endpoint, &message);
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let input = rt::BOOTSTRAP_CAP0;
    let events = rt::BOOTSTRAP_CAP1;
    let mmio_address = match rt::device_map(input) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    send_bytes(MAPPED);
    let mmio = Mmio::new(mmio_address);
    if mmio.initialize(INPUT_DEVICE_ID).is_err() {
        fail();
    }
    send_bytes(MMIO_OK);

    let queue_handle = match rt::dma_create(QUEUE_PAGES, false) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let queue_va = match rt::dma_map(queue_handle) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    let queue_pa = match rt::dma_phys(queue_handle) {
        Ok(address) if address != 0 && address % 4096 == 0 => address,
        _ => fail(),
    };
    if mmio
        .setup_queue(
            0,
            QUEUE_NUM,
            queue_pa + DESC_OFFSET,
            queue_pa + AVAIL_OFFSET,
            queue_pa + USED_OFFSET,
        )
        .is_err()
    {
        fail();
    }
    mmio.driver_ok();
    let mut queue = MultiQueue::new(
        QUEUE_NUM,
        queue_va + DESC_OFFSET,
        queue_va + AVAIL_OFFSET,
        queue_va + USED_OFFSET,
    );
    let event_va = queue_va + EVENT_OFFSET;
    let event_pa = queue_pa + EVENT_OFFSET;
    let mut index = 0u16;
    while index < EVENT_COUNT {
        let buffer = VirtioBuffer {
            va: event_va + (index as u64) * (EVENT_BYTES as u64),
            pa: event_pa + (index as u64) * (EVENT_BYTES as u64),
            len: EVENT_BYTES,
        };
        if !queue.post_buffer(index, buffer, true) {
            fail();
        }
        index += 1;
    }
    mmio.notify(0);
    send_bytes(QUEUE_OK);
    send_bytes(READY);

    let mut irq_seen = false;
    loop {
        if rt::device_irq_wait_blocking(input).is_err() {
            fail();
        }
        if !irq_seen {
            irq_seen = true;
            send_bytes(IRQ_OK);
        }
        let status = mmio.interrupt_status();
        if status != 0 {
            mmio.interrupt_ack(status);
        }
        if rt::device_irq_ack(input).is_err() {
            fail();
        }
        let mut reposted = false;
        loop {
            let (descriptor, used) = match queue.consume_used() {
                Some(entry) => entry,
                None => break,
            };
            if descriptor >= EVENT_COUNT as u32 {
                fail();
            }
            let buffer_va = event_va + (descriptor as u64) * (EVENT_BYTES as u64);
            let mut bounded = if used > EVENT_BYTES {
                EVENT_BYTES
            } else {
                used
            };
            bounded -= bounded % 8;
            let mut event_index = 0u32;
            while event_index < bounded / 8 {
                let base = buffer_va + (event_index as u64) * 8;
                let kind = read_u16(base, 0);
                let code = read_u16(base, 2);
                let value = read_u32(base, 4);
                if kind == EV_KEY {
                    print_key(kind, code, value);
                    send_event(events, kind, code, value);
                }
                event_index += 1;
            }
            let buffer = VirtioBuffer {
                va: buffer_va,
                pa: event_pa + (descriptor as u64) * (EVENT_BYTES as u64),
                len: EVENT_BYTES,
            };
            if !queue.post_buffer(descriptor as u16, buffer, true) {
                fail();
            }
            reposted = true;
        }
        if reposted {
            mmio.notify(0);
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
