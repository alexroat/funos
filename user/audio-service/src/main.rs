//! M4d.1 virtio-snd audio service (playback self-test).
//!
//! The service owns the virtio-sound Device capability, configures playback
//! stream 0 as S16/48000 Hz/stereo, starts it, submits four 4096-byte periods
//! containing a 440 Hz square-wave tone, waits for TX completions, and stops
//! the stream. It is the audio equivalent of the block/net self-tests; a
//! control API and H618 codec driver come later.

#![no_std]
#![no_main]

use capax_runtime as rt;
use capax_virtio::{Buffer, PciConfig, Transport, VirtQueue};

static START: &[u8] = b"capax-audio: start\n";
static MAPPED: &[u8] = b"capax-audio: device mapped\n";
static MMIO_OK: &[u8] = b"capax-audio: virtio mmio ok\n";
static PCI_OK: &[u8] = b"capax-audio: virtio pci ok\n";
static STREAMS: &[u8] = b"capax-audio: streams ";
static QUEUES_OK: &[u8] = b"capax-audio: queues ok\n";
static PARAMS_OK: &[u8] = b"capax-audio: params ok\n";
static PREPARE_OK: &[u8] = b"capax-audio: prepare ok\n";
static START_OK: &[u8] = b"capax-audio: start ok\n";
static TONE_OK: &[u8] = b"capax-audio: tone ok\n";
static STOP_OK: &[u8] = b"capax-audio: stop ok\n";
static RELEASE_OK: &[u8] = b"capax-audio: release ok\n";
static READY: &[u8] = b"capax-audio: ready\n";
static FAILED: &[u8] = b"capax-audio: failed\n";

const AUDIO_DEVICE_ID: u32 = 25;
const QUEUE_NUM: u16 = 8;
const DMA_PAGES: u32 = 16;
const CTRL_DESC: u64 = 0x0000;
const CTRL_AVAIL: u64 = 0x1000;
const CTRL_USED: u64 = 0x2000;
const CTRL_REQUEST: u64 = 0x3000;
const CTRL_RESPONSE: u64 = 0x3100;
const EVENT_DESC: u64 = 0x4000;
const EVENT_AVAIL: u64 = 0x5000;
const EVENT_USED: u64 = 0x6000;
const EVENT_BUFFER: u64 = 0x7000;
const TX_DESC: u64 = 0x8000;
const TX_AVAIL: u64 = 0x9000;
const TX_USED: u64 = 0xa000;
const TX_XFER: u64 = 0xb000;
const TX_STATUS: u64 = 0xb100;
const TX_DATA: u64 = 0xb200;
const RX_DESC: u64 = 0xd000;
const RX_AVAIL: u64 = 0xe000;
const RX_USED: u64 = 0xf000;
const PERIOD_BYTES: usize = 4096;
const BUFFER_BYTES: u32 = 16384;
const PERIOD_BYTES_U32: u32 = 4096;
const CHANNELS: u8 = 2;
const FORMAT_S16: u8 = 5;
const RATE_48000: u8 = 7;
const PCM_SET_PARAMS: u32 = 0x0101;
const PCM_PREPARE: u32 = 0x0102;
const PCM_RELEASE: u32 = 0x0103;
const PCM_START: u32 = 0x0104;
const PCM_STOP: u32 = 0x0105;
const SND_OK: u32 = 0x8000;
const TONE_FREQUENCY: u32 = 440;
const SAMPLE_RATE: u32 = 48000;
const AMPLITUDE: i16 = 8000;
const PERIODS: usize = 16;

fn send_bytes(bytes: &[u8]) {
    let _ = rt::write(bytes);
}

fn fail() -> ! {
    send_bytes(FAILED);
    rt::exit(1)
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

fn rd(address: u64, offset: usize) -> u8 {
    // SAFETY: address points into the service's mapped DMA buffer.
    unsafe { (address as *const u8).add(offset).read_volatile() }
}

fn wr(address: u64, offset: usize, value: u8) {
    // SAFETY: same mapped-DMA contract as rd.
    unsafe {
        (address as *mut u8).add(offset).write_volatile(value);
    }
}

fn wr16(address: u64, offset: usize, value: u16) {
    wr(address, offset, value as u8);
    wr(address, offset + 1, (value >> 8) as u8);
}

fn wr32(address: u64, offset: usize, value: u32) {
    wr(address, offset, value as u8);
    wr(address, offset + 1, (value >> 8) as u8);
    wr(address, offset + 2, (value >> 16) as u8);
    wr(address, offset + 3, (value >> 24) as u8);
}

fn rd32(address: u64, offset: usize) -> u32 {
    rd(address, offset) as u32
        | ((rd(address, offset + 1) as u32) << 8)
        | ((rd(address, offset + 2) as u32) << 16)
        | ((rd(address, offset + 3) as u32) << 24)
}

fn zero(address: u64, length: usize) {
    let mut index = 0usize;
    while index < length {
        wr(address, index, 0);
        index += 1;
    }
}

fn wait_queue(transport: &Transport, queue: &VirtQueue, device: u32) -> bool {
    let mut spins = 0u64;
    loop {
        if queue.used_pending() {
            return true;
        }
        if transport.polls() {
            spins += 1;
            if spins > 100_000_000 {
                return false;
            }
            core::hint::spin_loop();
            continue;
        }
        if rt::device_irq_wait_blocking(device).is_err() {
            return false;
        }
        if queue.used_pending() {
            return true;
        }
        let status = transport.interrupt_status();
        if status != 0 {
            transport.interrupt_ack(status);
        }
        if rt::device_irq_ack(device).is_err() {
            return false;
        }
    }
}

fn finish_queue(transport: &Transport, queue: &mut VirtQueue, device: u32) -> bool {
    if queue.consume_used().is_none() {
        return false;
    }
    let status = transport.interrupt_status();
    if status != 0 {
        transport.interrupt_ack(status);
    }
    rt::device_irq_ack(device).is_ok()
}

fn control_request(
    transport: &Transport,
    queue: &mut VirtQueue,
    device: u32,
    request_va: u64,
    request_pa: u64,
    request_len: u32,
    response_va: u64,
    response_pa: u64,
) -> bool {
    let request = Buffer {
        va: request_va,
        pa: request_pa,
        len: request_len,
    };
    let response = Buffer {
        va: response_va,
        pa: response_pa,
        len: 4,
    };
    if !queue.submit_two(request, response) {
        return false;
    }
    transport.notify(0);
    if !wait_queue(transport, queue, device) {
        return false;
    }
    if !finish_queue(transport, queue, device) {
        return false;
    }
    rd32(response_va, 0) == SND_OK
}

fn pcm_header(va: u64, code: u32) {
    zero(va, 8);
    wr32(va, 0, code);
    wr32(va, 4, 0);
}

fn set_params(
    transport: &Transport,
    queue: &mut VirtQueue,
    device: u32,
    request_va: u64,
    request_pa: u64,
    response_va: u64,
    response_pa: u64,
) -> bool {
    zero(request_va, 24);
    wr32(request_va, 0, PCM_SET_PARAMS);
    wr32(request_va, 4, 0);
    wr32(request_va, 8, BUFFER_BYTES);
    wr32(request_va, 12, PERIOD_BYTES_U32);
    wr32(request_va, 16, 0);
    wr(request_va, 20, CHANNELS);
    wr(request_va, 21, FORMAT_S16);
    wr(request_va, 22, RATE_48000);
    wr(request_va, 23, 0);
    control_request(
        transport,
        queue,
        device,
        request_va,
        request_pa,
        24,
        response_va,
        response_pa,
    )
}

fn pcm_command(
    transport: &Transport,
    queue: &mut VirtQueue,
    device: u32,
    request_va: u64,
    request_pa: u64,
    response_va: u64,
    response_pa: u64,
    code: u32,
) -> bool {
    pcm_header(request_va, code);
    control_request(
        transport,
        queue,
        device,
        request_va,
        request_pa,
        8,
        response_va,
        response_pa,
    )
}

fn fill_tone(data_va: u64) {
    let frames = PERIOD_BYTES / (CHANNELS as usize * 2);
    let mut frame = 0usize;
    while frame < frames {
        let phase = ((frame as u32) * TONE_FREQUENCY) % SAMPLE_RATE;
        let sample = if phase < SAMPLE_RATE / 2 {
            AMPLITUDE
        } else {
            -AMPLITUDE
        };
        let mut channel = 0usize;
        while channel < CHANNELS as usize {
            let offset = (frame * CHANNELS as usize + channel) * 2;
            wr16(data_va, offset, sample as u16);
            channel += 1;
        }
        frame += 1;
    }
}

fn transmit_period(
    transport: &Transport,
    queue: &mut VirtQueue,
    device: u32,
    xfer_va: u64,
    xfer_pa: u64,
    data_va: u64,
    data_pa: u64,
    status_va: u64,
    status_pa: u64,
) -> bool {
    wr32(xfer_va, 0, 0);
    zero(status_va, 8);
    let xfer = Buffer {
        va: xfer_va,
        pa: xfer_pa,
        len: 4,
    };
    let data = Buffer {
        va: data_va,
        pa: data_pa,
        len: PERIOD_BYTES as u32,
    };
    let status = Buffer {
        va: status_va,
        pa: status_pa,
        len: 8,
    };
    if !queue.submit_three(xfer, data, status, false, true) {
        return false;
    }
    transport.notify(2);
    if !wait_queue(transport, queue, device) {
        return false;
    }
    if !finish_queue(transport, queue, device) {
        return false;
    }
    rd32(status_va, 0) == SND_OK
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let device = rt::BOOTSTRAP_CAP0;
    let control = rt::BOOTSTRAP_CAP1;
    let mmio_address = match rt::device_map(device) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    send_bytes(MAPPED);
    let description = match rt::device_info(device) {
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
        Transport::pci_features(&config, AUDIO_DEVICE_ID, 0)
    } else {
        Transport::mmio_features(mmio_address, AUDIO_DEVICE_ID, 0)
    };
    let transport = match transport {
        Ok(transport) => transport,
        Err(_) => fail(),
    };
    send_bytes(if transport.is_pci() { PCI_OK } else { MMIO_OK });

    let queue_handle = match rt::dma_create(DMA_PAGES, false) {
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
    let queues = [
        (CTRL_DESC, CTRL_AVAIL, CTRL_USED),
        (EVENT_DESC, EVENT_AVAIL, EVENT_USED),
        (TX_DESC, TX_AVAIL, TX_USED),
        (RX_DESC, RX_AVAIL, RX_USED),
    ];
    let mut index = 0usize;
    while index < queues.len() {
        let (desc, avail, used) = queues[index];
        if transport
            .setup_queue(
                index as u32,
                QUEUE_NUM,
                queue_pa + desc,
                queue_pa + avail,
                queue_pa + used,
            )
            .is_err()
        {
            fail();
        }
        index += 1;
    }
    transport.driver_ok();
    let mut ctrl = VirtQueue::new(
        QUEUE_NUM,
        queue_va + CTRL_DESC,
        queue_va + CTRL_AVAIL,
        queue_va + CTRL_USED,
    );
    let mut event = VirtQueue::new(
        QUEUE_NUM,
        queue_va + EVENT_DESC,
        queue_va + EVENT_AVAIL,
        queue_va + EVENT_USED,
    );
    let mut tx = VirtQueue::new(
        QUEUE_NUM,
        queue_va + TX_DESC,
        queue_va + TX_AVAIL,
        queue_va + TX_USED,
    );
    send_bytes(QUEUES_OK);

    let streams = transport.config_read32(4);
    send_bytes(STREAMS);
    print_u32(streams);
    let _ = rt::write(b"\n");
    if streams == 0 {
        fail();
    }
    let event_buffer = Buffer {
        va: queue_va + EVENT_BUFFER,
        pa: queue_pa + EVENT_BUFFER,
        len: 8,
    };
    if event.submit_one(event_buffer, true) {
        transport.notify(1);
    }

    let ctrl_request_va = queue_va + CTRL_REQUEST;
    let ctrl_request_pa = queue_pa + CTRL_REQUEST;
    let ctrl_response_va = queue_va + CTRL_RESPONSE;
    let ctrl_response_pa = queue_pa + CTRL_RESPONSE;
    if !set_params(
        &transport,
        &mut ctrl,
        device,
        ctrl_request_va,
        ctrl_request_pa,
        ctrl_response_va,
        ctrl_response_pa,
    ) {
        fail();
    }
    send_bytes(PARAMS_OK);
    if !pcm_command(
        &transport,
        &mut ctrl,
        device,
        ctrl_request_va,
        ctrl_request_pa,
        ctrl_response_va,
        ctrl_response_pa,
        PCM_PREPARE,
    ) {
        fail();
    }
    send_bytes(PREPARE_OK);
    if !pcm_command(
        &transport,
        &mut ctrl,
        device,
        ctrl_request_va,
        ctrl_request_pa,
        ctrl_response_va,
        ctrl_response_pa,
        PCM_START,
    ) {
        fail();
    }
    send_bytes(START_OK);

    let xfer_va = queue_va + TX_XFER;
    let xfer_pa = queue_pa + TX_XFER;
    let status_va = queue_va + TX_STATUS;
    let status_pa = queue_pa + TX_STATUS;
    let data_va = queue_va + TX_DATA;
    let data_pa = queue_pa + TX_DATA;
    fill_tone(data_va);
    let mut period = 0usize;
    while period < PERIODS {
        if !transmit_period(
            &transport, &mut tx, device, xfer_va, xfer_pa, data_va, data_pa, status_va, status_pa,
        ) {
            fail();
        }
        period += 1;
    }
    send_bytes(TONE_OK);
    if !pcm_command(
        &transport,
        &mut ctrl,
        device,
        ctrl_request_va,
        ctrl_request_pa,
        ctrl_response_va,
        ctrl_response_pa,
        PCM_STOP,
    ) {
        fail();
    }
    send_bytes(STOP_OK);
    if !pcm_command(
        &transport,
        &mut ctrl,
        device,
        ctrl_request_va,
        ctrl_request_pa,
        ctrl_response_va,
        ctrl_response_pa,
        PCM_RELEASE,
    ) {
        fail();
    }
    send_bytes(RELEASE_OK);
    send_bytes(READY);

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
