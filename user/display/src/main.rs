//! M4a.4 user-space virtio-gpu 2D display service.
//!
//! The init device manager hands this process a GPU Device capability. It maps
//! the GPU MMIO page, owns the virtio control queue, negotiates modern
//! virtio-mmio, creates a 2D resource backed by a 640x480 surface, draws a
//! deterministic four-quadrant pattern, and scans it out. Every command is
//! completed through a real GIC SPI interrupt (Device IRQ wait/ack).

#![no_std]
#![no_main]

use funos_runtime as rt;
use funos_virtio::{Buffer as VirtioBuffer, PciConfig, Transport, VirtQueue};

static START: &[u8] = b"funos-display: start\n";
static MAPPED: &[u8] = b"funos-display: device mapped\n";
static MMIO_OK: &[u8] = b"funos-display: virtio mmio ok\n";
static PCI_OK: &[u8] = b"funos-display: virtio pci ok\n";
static MAGIC_FAILED: &[u8] = b"funos-display: bad magic\n";
static VERSION_FAILED: &[u8] = b"funos-display: bad mmio version\n";
static DEVICE_FAILED: &[u8] = b"funos-display: bad device id\n";
static FEATURES_FAILED: &[u8] = b"funos-display: feature negotiation failed\n";
static QUEUE_OK: &[u8] = b"funos-display: queue ok\n";
static IRQ_OK: &[u8] = b"funos-display: irq ok\n";
static POLL_OK: &[u8] = b"funos-display: poll ok\n";
static DISPLAY_INFO_PREFIX: &[u8] = b"funos-display: display info ";
static RESOURCE_OK: &[u8] = b"funos-display: resource ok\n";
static BACKING_OK: &[u8] = b"funos-display: backing ok\n";
static SCANOUT_OK: &[u8] = b"funos-display: scanout ok\n";
static TRANSFER_OK: &[u8] = b"funos-display: transfer ok\n";
static FLUSH_OK: &[u8] = b"funos-display: flush ok\n";
static READY: &[u8] = b"funos-display: test pattern ready\n";
static CONTROL_OK: &[u8] = b"funos-display: surface shared\n";
static FAILED: &[u8] = b"funos-display: failed\n";

const GPU_DEVICE_ID: u32 = 16;
const GPU_FORMAT_B8G8R8A8_UNORM: u32 = 1;

const CMD_GET_DISPLAY_INFO: u32 = 0x0100;
const CMD_RESOURCE_CREATE_2D: u32 = 0x0101;
const CMD_SET_SCANOUT: u32 = 0x0103;
const CMD_RESOURCE_FLUSH: u32 = 0x0104;
const CMD_TRANSFER_TO_HOST_2D: u32 = 0x0105;
const CMD_RESOURCE_ATTACH_BACKING: u32 = 0x0106;

const RESP_OK_NODATA: u32 = 0x1100;
const RESP_OK_DISPLAY_INFO: u32 = 0x1101;

const QUEUE_NUM: u16 = 8;
const QUEUE_PAGES: u32 = 4;
const DESC_OFFSET: u64 = 0;
const AVAIL_OFFSET: u64 = 0x1000;
const USED_OFFSET: u64 = 0x2000;
const REQUEST_OFFSET: u64 = 0x3000;
const RESPONSE_OFFSET: u64 = 0x3400;
const RESPONSE_MAX: u32 = 512;
const SURFACE_MAX_PAGES: u32 = 512;
const RESOURCE_ID: u32 = 1;
const SCANOUT_ID: u32 = 0;

const PIXEL_RED: u32 = 0xFFFF_0000;
const PIXEL_GREEN: u32 = 0xFF00_FF00;
const PIXEL_BLUE: u32 = 0xFF00_00FF;
const PIXEL_WHITE: u32 = 0xFFFF_FFFF;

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

fn write_u32(address: u64, offset: u64, value: u32) {
    // SAFETY: request/response buffers live in the process's DMA mapping.
    unsafe { ((address + offset) as *mut u32).write_volatile(value) }
}

fn write_u64(address: u64, offset: u64, value: u64) {
    // SAFETY: same DMA-buffer contract as write_u32.
    unsafe { ((address + offset) as *mut u64).write_volatile(value) }
}

fn read_u32(address: u64, offset: u64) -> u32 {
    // SAFETY: response/used-ring memory is written by the virtio device.
    unsafe { ((address + offset) as *const u32).read_volatile() }
}

fn zero_buffer(address: u64, bytes: u32) {
    let words = bytes / 4;
    let mut index = 0u32;
    while index < words {
        write_u32(address, (index as u64) * 4, 0);
        index += 1;
    }
}

fn header(address: u64, command: u32) {
    zero_buffer(address, 64);
    write_u32(address, 0, command);
}

/// Wait for a used-ring entry. Both transports use a kernel Device interrupt
/// wait when an interrupt route is available; polling is only a fallback for a
/// transport reported without an IRQ source.
fn wait_completion(transport: &Transport, queue: &VirtQueue, gpu: u32) -> bool {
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
            if rt::device_irq_wait_blocking(gpu).is_err() {
                return false;
            }
            if queue.used_pending() {
                return true;
            }
            // Legacy PCI INTx lines can be shared with another device. A wake
            // for that device does not complete the GPU command: clear any GPU
            // status we can see, acknowledge the shared line, and re-arm.
            let status = transport.interrupt_status();
            if status != 0 {
                transport.interrupt_ack(status);
            }
            if rt::device_irq_ack(gpu).is_err() {
                return false;
            }
        }
    }
}

/// Submit a request/response chain, wait for completion, clear the device
/// interrupt status, acknowledge the kernel source, and check the response
/// type. The first completion prints the transport-specific marker.
fn send_command(
    transport: &Transport,
    queue: &mut VirtQueue,
    gpu: u32,
    request_va: u64,
    response_va: u64,
    request_pa: u64,
    response_pa: u64,
    request_len: u32,
    expected_response: u32,
    completion_seen: &mut bool,
) -> bool {
    zero_buffer(response_va, RESPONSE_MAX);
    let request = VirtioBuffer {
        va: request_va,
        pa: request_pa,
        len: request_len,
    };
    let response = VirtioBuffer {
        va: response_va,
        pa: response_pa,
        len: RESPONSE_MAX,
    };
    if !queue.submit_two(request, response) {
        return false;
    }
    transport.notify(0);
    if !wait_completion(transport, queue, gpu) {
        return false;
    }
    if !*completion_seen {
        *completion_seen = true;
        send_bytes(if transport.polls() { POLL_OK } else { IRQ_OK });
    }
    let status = transport.interrupt_status();
    if status != 0 {
        transport.interrupt_ack(status);
    }
    if rt::device_irq_ack(gpu).is_err() {
        return false;
    }
    match queue.consume_used() {
        Some((0, _)) => {}
        _ => return false,
    }
    read_u32(response_va, 0) == expected_response
}

fn parse_display_info(response_va: u64) -> Option<(u32, u32)> {
    let mut index = 0u32;
    while index < 16 {
        let base = 24u64 + (index as u64) * 24;
        let enabled = read_u32(response_va, base + 16);
        if enabled != 0 {
            let width = read_u32(response_va, base + 8);
            let height = read_u32(response_va, base + 12);
            if width != 0 && height != 0 {
                return Some((width, height));
            }
        }
        index += 1;
    }
    None
}

fn fill_test_pattern(address: u64, width: u32, height: u32) {
    let half_width = width / 2;
    let half_height = height / 2;
    let mut y = 0u32;
    while y < height {
        let left = if y < half_height {
            PIXEL_RED
        } else {
            PIXEL_BLUE
        };
        let right = if y < half_height {
            PIXEL_GREEN
        } else {
            PIXEL_WHITE
        };
        let mut x = 0u32;
        while x < width {
            let color = if x < half_width { left } else { right };
            let offset = ((y as u64) * (width as u64) + x as u64) * 4;
            // SAFETY: the surface mapping is normal user memory owned by this
            // process; the DSB before the transfer command orders these writes.
            unsafe { ((address + offset) as *mut u32).write(color) }
            x += 1;
        }
        y += 1;
    }
}

fn commit_rect(
    transport: &Transport,
    queue: &mut VirtQueue,
    gpu: u32,
    request_va: u64,
    response_va: u64,
    request_pa: u64,
    response_pa: u64,
    completion_seen: &mut bool,
    surface_width: u32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> bool {
    header(request_va, CMD_TRANSFER_TO_HOST_2D);
    write_u32(request_va, 24, x);
    write_u32(request_va, 28, y);
    write_u32(request_va, 32, width);
    write_u32(request_va, 36, height);
    write_u64(
        request_va,
        40,
        ((y as u64) * (surface_width as u64) + x as u64) * 4,
    );
    write_u32(request_va, 48, RESOURCE_ID);
    write_u32(request_va, 52, 0);
    if !send_command(
        transport,
        queue,
        gpu,
        request_va,
        response_va,
        request_pa,
        response_pa,
        56,
        RESP_OK_NODATA,
        completion_seen,
    ) {
        return false;
    }
    header(request_va, CMD_RESOURCE_FLUSH);
    write_u32(request_va, 24, x);
    write_u32(request_va, 28, y);
    write_u32(request_va, 32, width);
    write_u32(request_va, 36, height);
    write_u32(request_va, 40, RESOURCE_ID);
    write_u32(request_va, 44, 0);
    send_command(
        transport,
        queue,
        gpu,
        request_va,
        response_va,
        request_pa,
        response_pa,
        48,
        RESP_OK_NODATA,
        completion_seen,
    )
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let gpu = rt::BOOTSTRAP_CAP0;
    let mmio_address = match rt::device_map(gpu) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    send_bytes(MAPPED);
    let description = match rt::device_info(gpu) {
        Ok(description) => description,
        Err(_) => fail(),
    };
    let transport = if description.kind == rt::DEVICE_KIND_VIRTIO_PCI {
        {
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
            Transport::pci(&config, GPU_DEVICE_ID)
        }
    } else {
        Transport::mmio(mmio_address, GPU_DEVICE_ID)
    };
    let transport = match transport {
        Ok(transport) => transport,
        Err(funos_virtio::Error::BadMagic) => {
            send_bytes(MAGIC_FAILED);
            fail();
        }
        Err(funos_virtio::Error::BadVersion) => {
            send_bytes(VERSION_FAILED);
            fail();
        }
        Err(funos_virtio::Error::BadDevice) => {
            send_bytes(DEVICE_FAILED);
            fail();
        }
        Err(_) => {
            send_bytes(FEATURES_FAILED);
            fail();
        }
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
    transport.driver_ok();
    let mut queue = VirtQueue::new(
        QUEUE_NUM,
        queue_va + DESC_OFFSET,
        queue_va + AVAIL_OFFSET,
        queue_va + USED_OFFSET,
    );
    let request_va = queue_va + REQUEST_OFFSET;
    let response_va = queue_va + RESPONSE_OFFSET;
    let request_pa = queue_pa + REQUEST_OFFSET;
    let response_pa = queue_pa + RESPONSE_OFFSET;
    send_bytes(QUEUE_OK);

    let mut completion_seen = false;
    header(request_va, CMD_GET_DISPLAY_INFO);
    if !send_command(
        &transport,
        &mut queue,
        gpu,
        request_va,
        response_va,
        request_pa,
        response_pa,
        24,
        RESP_OK_DISPLAY_INFO,
        &mut completion_seen,
    ) {
        fail();
    }
    let (width, height) = match parse_display_info(response_va) {
        Some(dimensions) => dimensions,
        None => fail(),
    };
    send_bytes(DISPLAY_INFO_PREFIX);
    print_u32(width);
    send_bytes(b"x");
    print_u32(height);
    send_bytes(b"\n");

    let bytes = match (width as u64)
        .checked_mul(height as u64)
        .and_then(|value| value.checked_mul(4))
    {
        Some(bytes) => bytes,
        None => fail(),
    };
    let pages = (bytes + 4095) / 4096;
    if pages == 0 || pages > SURFACE_MAX_PAGES as u64 {
        fail();
    }
    let surface_handle = match rt::dma_create(pages as u32, true) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let surface_va = match rt::dma_map(surface_handle) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    let surface_pa = match rt::dma_phys(surface_handle) {
        Ok(address) if address != 0 && address % 4096 == 0 => address,
        _ => fail(),
    };
    fill_test_pattern(surface_va, width, height);

    header(request_va, CMD_RESOURCE_CREATE_2D);
    write_u32(request_va, 24, RESOURCE_ID);
    write_u32(request_va, 28, GPU_FORMAT_B8G8R8A8_UNORM);
    write_u32(request_va, 32, width);
    write_u32(request_va, 36, height);
    if !send_command(
        &transport,
        &mut queue,
        gpu,
        request_va,
        response_va,
        request_pa,
        response_pa,
        40,
        RESP_OK_NODATA,
        &mut completion_seen,
    ) {
        fail();
    }
    send_bytes(RESOURCE_OK);

    header(request_va, CMD_RESOURCE_ATTACH_BACKING);
    write_u32(request_va, 24, RESOURCE_ID);
    write_u32(request_va, 28, 1);
    write_u64(request_va, 32, surface_pa);
    write_u32(request_va, 40, bytes as u32);
    write_u32(request_va, 44, 0);
    if !send_command(
        &transport,
        &mut queue,
        gpu,
        request_va,
        response_va,
        request_pa,
        response_pa,
        48,
        RESP_OK_NODATA,
        &mut completion_seen,
    ) {
        fail();
    }
    send_bytes(BACKING_OK);

    header(request_va, CMD_SET_SCANOUT);
    write_u32(request_va, 24, 0);
    write_u32(request_va, 28, 0);
    write_u32(request_va, 32, width);
    write_u32(request_va, 36, height);
    write_u32(request_va, 40, SCANOUT_ID);
    write_u32(request_va, 44, RESOURCE_ID);
    if !send_command(
        &transport,
        &mut queue,
        gpu,
        request_va,
        response_va,
        request_pa,
        response_pa,
        48,
        RESP_OK_NODATA,
        &mut completion_seen,
    ) {
        fail();
    }
    send_bytes(SCANOUT_OK);

    header(request_va, CMD_TRANSFER_TO_HOST_2D);
    write_u32(request_va, 24, 0);
    write_u32(request_va, 28, 0);
    write_u32(request_va, 32, width);
    write_u32(request_va, 36, height);
    write_u64(request_va, 40, 0);
    write_u32(request_va, 48, RESOURCE_ID);
    write_u32(request_va, 52, 0);
    if !send_command(
        &transport,
        &mut queue,
        gpu,
        request_va,
        response_va,
        request_pa,
        response_pa,
        56,
        RESP_OK_NODATA,
        &mut completion_seen,
    ) {
        fail();
    }
    send_bytes(TRANSFER_OK);

    header(request_va, CMD_RESOURCE_FLUSH);
    write_u32(request_va, 24, 0);
    write_u32(request_va, 28, 0);
    write_u32(request_va, 32, width);
    write_u32(request_va, 36, height);
    write_u32(request_va, 40, RESOURCE_ID);
    write_u32(request_va, 44, 0);
    if !send_command(
        &transport,
        &mut queue,
        gpu,
        request_va,
        response_va,
        request_pa,
        response_pa,
        48,
        RESP_OK_NODATA,
        &mut completion_seen,
    ) {
        fail();
    }
    send_bytes(FLUSH_OK);
    send_bytes(READY);

    // Expose the surface and a private damage endpoint to the terminal
    // service. The control endpoint is a one-way bootstrap handoff channel:
    // display only sends the two capability messages; damage returns on the
    // private endpoint.
    let damage_endpoint = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let damage_for_terminal =
        match rt::cap_dup(damage_endpoint, rt::RIGHTS_SEND | rt::RIGHTS_TRANSFER) {
            Ok(handle) => handle,
            Err(_) => fail(),
        };
    let surface_for_terminal = match rt::cap_dup(
        surface_handle,
        rt::RIGHTS_MAP | rt::RIGHTS_READ | rt::RIGHTS_WRITE | rt::RIGHTS_TRANSFER,
    ) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let surface_message = rt::display_surface_message(width, height);
    if rt::endpoint_send_cap_blocking(rt::BOOTSTRAP_CAP1, &surface_message, surface_for_terminal)
        .is_err()
    {
        fail();
    }
    let damage_message = rt::Message::new(rt::MSG_DISPLAY_DAMAGE_ENDPOINT);
    if rt::endpoint_send_cap_blocking(rt::BOOTSTRAP_CAP1, &damage_message, damage_for_terminal)
        .is_err()
    {
        fail();
    }
    send_bytes(CONTROL_OK);

    loop {
        let message = match rt::endpoint_recv_blocking(damage_endpoint) {
            Ok(message) => message,
            Err(_) => fail(),
        };
        let (x, y, requested_width, requested_height) = match rt::display_damage(&message) {
            Some(rect) => rect,
            None => continue,
        };
        if requested_width == 0 || requested_height == 0 || x >= width || y >= height {
            continue;
        }
        let dirty_width = if requested_width > width - x {
            width - x
        } else {
            requested_width
        };
        let dirty_height = if requested_height > height - y {
            height - y
        } else {
            requested_height
        };
        if !commit_rect(
            &transport,
            &mut queue,
            gpu,
            request_va,
            response_va,
            request_pa,
            response_pa,
            &mut completion_seen,
            width,
            x,
            y,
            dirty_width,
            dirty_height,
        ) {
            fail();
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
