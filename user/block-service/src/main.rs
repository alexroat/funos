//! M4b virtio-blk service.
//!
//! The service owns the block Device capability, initializes modern virtio and
//! queue 0, reads capacity, and performs a sector write/read self-test using
//! the queue DMA buffer's spare pages. The next M4b increment adds a block API,
//! filesystem and file handles.

#![no_std]
#![no_main]

use capax_runtime as rt;
use capax_virtio::{Buffer, PciConfig, Transport, VirtQueue};

static START: &[u8] = b"capax-block: start\n";
static MAPPED: &[u8] = b"capax-block: device mapped\n";
static MMIO_OK: &[u8] = b"capax-block: virtio mmio ok\n";
static PCI_OK: &[u8] = b"capax-block: virtio pci ok\n";
static QUEUE_OK: &[u8] = b"capax-block: queue ok\n";
static CAPACITY_PREFIX: &[u8] = b"capax-block: capacity ";
static WRITE_OK: &[u8] = b"capax-block: write ok\n";
static READ_OK: &[u8] = b"capax-block: read ok\n";
static IO_OK: &[u8] = b"capax-block: io ok\n";
static ATTACHED: &[u8] = b"capax-block: attached\n";
static READY: &[u8] = b"capax-block: ready\n";
static FAILED: &[u8] = b"capax-block: failed\n";

const BLOCK_DEVICE_ID: u32 = 2;
const QUEUE_NUM: u16 = 8;
const QUEUE_PAGES: u32 = 4;
const SECTOR_BYTES: usize = 512;
const TEST_SECTOR: u32 = 2047;
const WRITE_OFFSET: u64 = 0x3020;
const READ_OFFSET: u64 = 0x3220;
const HEADER_OFFSET: u64 = 0x3000;
const STATUS_OFFSET: u64 = 0x3010;
const PATTERN_XOR: u8 = 0x5a;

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

/// Wait until the current queue request completes. On arm64/PCI with an IRQ,
/// the Device capability wait is used; a spuriously shared IRQ is rearmed.
fn wait_completion(transport: &Transport, queue: &VirtQueue, block: u32) -> bool {
    if transport.polls() {
        let mut spins = 0u64;
        while !queue.used_pending() {
            spins += 1;
            if spins > 100_000_000 {
                return false;
            }
            core::hint::spin_loop();
        }
        true
    } else {
        loop {
            if rt::device_irq_wait_blocking(block).is_err() {
                return false;
            }
            if queue.used_pending() {
                return true;
            }
            let status = transport.interrupt_status();
            if status != 0 {
                transport.interrupt_ack(status);
            }
            if rt::device_irq_ack(block).is_err() {
                return false;
            }
        }
    }
}

/// Submit one virtio-blk request and return the device status byte.
fn issue_request(
    transport: &Transport,
    queue: &mut VirtQueue,
    block: u32,
    queue_va: u64,
    queue_pa: u64,
    data_offset: u64,
    sector: u32,
    write: bool,
) -> u8 {
    let header_va = queue_va + HEADER_OFFSET;
    let header_pa = queue_pa + HEADER_OFFSET;
    let status_va = queue_va + STATUS_OFFSET;
    let status_pa = queue_pa + STATUS_OFFSET;
    let data_va = queue_va + data_offset;
    let data_pa = queue_pa + data_offset;
    // SAFETY: all of these addresses are inside the service's mapped queue DMA
    // buffer, and the header/status fields are device-visible by design.
    unsafe {
        (header_va as *mut u32).write_volatile(if write { 1 } else { 0 });
        ((header_va + 4) as *mut u32).write_volatile(0u32);
        ((header_va + 8) as *mut u64).write_volatile(sector as u64);
        (status_va as *mut u8).write_volatile(0xff);
    }
    let header = Buffer {
        va: header_va,
        pa: header_pa,
        len: 16,
    };
    let data = Buffer {
        va: data_va,
        pa: data_pa,
        len: SECTOR_BYTES as u32,
    };
    let status = Buffer {
        va: status_va,
        pa: status_pa,
        len: 1,
    };
    if !queue.submit_three(header, data, status, !write, true) {
        return 2;
    }
    transport.notify(0);
    if !wait_completion(transport, queue, block) {
        return 1;
    }
    if queue.consume_used().is_none() {
        return 1;
    }
    let status_byte = unsafe { (status_va as *const u8).read_volatile() };
    let isr = transport.interrupt_status();
    if isr != 0 {
        transport.interrupt_ack(isr);
    }
    if rt::device_irq_ack(block).is_err() {
        return 1;
    }
    status_byte
}

#[inline(never)]
fn block_io_self_test(
    transport: &Transport,
    queue: &mut VirtQueue,
    block: u32,
    queue_va: u64,
    queue_pa: u64,
) -> bool {
    let write_va = queue_va + WRITE_OFFSET;
    let read_va = queue_va + READ_OFFSET;
    let mut index = 0usize;
    while index < SECTOR_BYTES {
        // SAFETY: both buffers are inside the service's mapped queue DMA.
        unsafe {
            (write_va as *mut u8)
                .add(index)
                .write_volatile((index as u8) ^ PATTERN_XOR);
            (read_va as *mut u8).add(index).write_volatile(0);
        }
        index += 1;
    }
    if issue_request(
        transport,
        queue,
        block,
        queue_va,
        queue_pa,
        WRITE_OFFSET,
        TEST_SECTOR,
        true,
    ) != 0
    {
        return false;
    }
    send_bytes(WRITE_OK);
    if issue_request(
        transport,
        queue,
        block,
        queue_va,
        queue_pa,
        READ_OFFSET,
        TEST_SECTOR,
        false,
    ) != 0
    {
        return false;
    }
    let mut verify = 0usize;
    while verify < SECTOR_BYTES {
        // SAFETY: the read buffer is inside the mapped queue DMA.
        let actual = unsafe { (read_va as *const u8).add(verify).read_volatile() };
        if actual != (verify as u8) ^ PATTERN_XOR {
            return false;
        }
        verify += 1;
    }
    send_bytes(READ_OK);
    true
}

fn copy_bytes(source: u64, destination: u64, count: usize) {
    let mut index = 0usize;
    while index < count {
        // SAFETY: both addresses are mapped normal memory owned by the block
        // service (shared mapping or queue DMA).
        unsafe {
            (destination as *mut u8)
                .add(index)
                .write_volatile((source as *const u8).add(index).read_volatile());
        }
        index += 1;
    }
}

/// Serve block read/write requests from the filesystem service using the
/// client-provided shared page. The block service keeps the queue DMA and
/// copies sector data, so no second DMA mapping is needed.
fn serve(
    transport: &Transport,
    queue: &mut VirtQueue,
    block: u32,
    request_endpoint: u32,
    reply_endpoint: u32,
    queue_va: u64,
    queue_pa: u64,
) -> ! {
    let attach = match rt::endpoint_recv_cap_blocking(request_endpoint) {
        Ok(received) if received.message.tag == rt::MSG_BLOCK_ATTACH => received,
        _ => fail(),
    };
    let shared_va = match rt::shared_map(attach.capability) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    send_bytes(ATTACHED);
    let mut attach_reply = rt::Message::new(rt::MSG_BLOCK_ATTACHED);
    attach_reply.len = 0;
    if rt::endpoint_send_blocking(reply_endpoint, &attach_reply).is_err() {
        fail();
    }
    loop {
        let message = match rt::endpoint_recv_blocking(request_endpoint) {
            Ok(message) => message,
            Err(_) => fail(),
        };
        let sector = message.words[0];
        let status = if message.tag == rt::MSG_BLOCK_WRITE {
            copy_bytes(shared_va, queue_va + WRITE_OFFSET, SECTOR_BYTES);
            issue_request(
                transport,
                queue,
                block,
                queue_va,
                queue_pa,
                WRITE_OFFSET,
                sector,
                true,
            )
        } else if message.tag == rt::MSG_BLOCK_READ {
            let status = issue_request(
                transport,
                queue,
                block,
                queue_va,
                queue_pa,
                READ_OFFSET,
                sector,
                false,
            );
            if status == 0 {
                copy_bytes(queue_va + READ_OFFSET, shared_va, SECTOR_BYTES);
            }
            status
        } else {
            2
        };
        let mut response = rt::Message::new(rt::MSG_BLOCK_DONE);
        response.words[0] = status as u32;
        response.len = 1;
        if rt::endpoint_send_blocking(reply_endpoint, &response).is_err() {
            fail();
        }
    }
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let block = rt::BOOTSTRAP_CAP0;
    let request_endpoint = rt::BOOTSTRAP_CAP1;
    let reply_endpoint = rt::BOOTSTRAP_CAP2;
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
    let queue_va = match rt::dma_map(queue_handle) {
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
    let mut queue = VirtQueue::new(QUEUE_NUM, queue_va, queue_va + 0x1000, queue_va + 0x2000);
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

    if !block_io_self_test(&transport, &mut queue, block, queue_va, queue_pa) {
        fail();
    }
    send_bytes(IO_OK);
    send_bytes(READY);
    serve(
        &transport,
        &mut queue,
        block,
        request_endpoint,
        reply_endpoint,
        queue_va,
        queue_pa,
    );
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
