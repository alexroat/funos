//! M4b first slice: virtio-blk service.
//!
//! This service owns the block Device capability, initializes the modern
//! virtio transport and queue, reads the device capacity from the config space,
//! and stays available on its control endpoint for block/filesystem clients.
//! The next M4b increment adds request/response I/O and the filesystem.

#![no_std]
#![no_main]

use funos_runtime as rt;
use funos_virtio::{PciConfig, Transport};

static START: &[u8] = b"funos-block: start\n";
static MAPPED: &[u8] = b"funos-block: device mapped\n";
static MMIO_OK: &[u8] = b"funos-block: virtio mmio ok\n";
static PCI_OK: &[u8] = b"funos-block: virtio pci ok\n";
static QUEUE_OK: &[u8] = b"funos-block: queue ok\n";
static CAPACITY_PREFIX: &[u8] = b"funos-block: capacity ";
static READY: &[u8] = b"funos-block: ready\n";
static FAILED: &[u8] = b"funos-block: failed\n";

const BLOCK_DEVICE_ID: u32 = 2;
const QUEUE_NUM: u16 = 8;
const QUEUE_PAGES: u32 = 4;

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

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let block = rt::BOOTSTRAP_CAP0;
    let control = rt::BOOTSTRAP_CAP1;
    let mmio_address = match rt::device_map(block) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    send_bytes(MAPPED);
    let description = match rt::device_info(block) {
        Ok(description) => description,
        Err(_) => fail(),
    };
    let transport = if description.kind == rt::DEVICE_KIND_VIRTIO_PCI {
        let config = PciConfig {
            base: mmio_address,
            device_id: description.device_id,
            common_offset: description.common_offset as u64,
            isr_offset: description.isr_offset as u64,
            device_offset: description.device_offset as u64,
            notify_offset: description.notify_offset as u64,
            notify_multiplier: description.notify_multiplier as u64,
            irq_available: description.irq != 0,
        };
        Transport::pci(&config, BLOCK_DEVICE_ID)
    } else {
        Transport::mmio(mmio_address, BLOCK_DEVICE_ID)
    };
    let transport = match transport {
        Ok(transport) => transport,
        Err(_) => fail(),
    };
    send_bytes(if transport.is_pci() { PCI_OK } else { MMIO_OK });

    let queue_handle = match rt::dma_create(QUEUE_PAGES, false) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let _queue_va = match rt::dma_map(queue_handle) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    let queue_pa = match rt::dma_phys(queue_handle) {
        Ok(address) if address != 0 && address % 4096 == 0 => address,
        _ => fail(),
    };
    if transport
        .setup_queue(0, QUEUE_NUM, queue_pa, queue_pa + 0x1000, queue_pa + 0x2000)
        .is_err()
    {
        fail();
    }
    transport.driver_ok();
    send_bytes(QUEUE_OK);

    // Virtio-blk config space: u64 capacity in 512-byte sectors at offset 0.
    let capacity_low = transport.config_read32(0);
    let capacity_high = transport.config_read32(4);
    send_bytes(CAPACITY_PREFIX);
    if capacity_high != 0 {
        print_u32(capacity_high);
        print_u32(capacity_low);
    } else {
        print_u32(capacity_low);
    }
    send_bytes(b"\n");
    send_bytes(READY);

    // Keep the service alive for the next M4b increment (block request/response
    // and filesystem clients). The init supervisor retains the peer endpoint.
    loop {
        if rt::endpoint_recv_blocking(control).is_err() {
            fail();
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
