//! M4c.1 virtio-net network service.
//!
//! This slice owns the virtio-net Device capability, configures one RX and one
//! TX virtqueue, reads the negotiated MAC, and proves the data path against
//! QEMU user-mode networking: ARP for 10.0.2.2, then an ICMP echo request and
//! reply. DHCP, the network stack API, TCP and HTTP are later M4c increments.

#![no_std]
#![no_main]

use capax_runtime as rt;
use capax_virtio::{Buffer, PciConfig, Transport, VirtQueue};

static START: &[u8] = b"capax-net: start\n";
static MAPPED: &[u8] = b"capax-net: device mapped\n";
static MMIO_OK: &[u8] = b"capax-net: virtio mmio ok\n";
static PCI_OK: &[u8] = b"capax-net: virtio pci ok\n";
static QUEUES_OK: &[u8] = b"capax-net: rx/tx queues ok\n";
static MAC_PREFIX: &[u8] = b"capax-net: mac ";
static ARP_OK: &[u8] = b"capax-net: arp ok\n";
static ICMP_OK: &[u8] = b"capax-net: icmp ok\n";
static IO_OK: &[u8] = b"capax-net: io ok\n";
static GW_PREFIX: &[u8] = b"capax-net: gateway mac ";
static FAILED: &[u8] = b"capax-net: failed\n";

const NET_DEVICE_ID: u32 = 1;
const VIRTIO_NET_F_MAC: u32 = 1 << 5;
const QUEUE_NUM: u16 = 8;
const DMA_PAGES: u32 = 8;
const RX_DESC: u64 = 0x0000;
const RX_AVAIL: u64 = 0x1000;
const RX_USED: u64 = 0x2000;
const RX_DATA: u64 = 0x3000;
const TX_DESC: u64 = 0x4000;
const TX_AVAIL: u64 = 0x5000;
const TX_USED: u64 = 0x6000;
const TX_DATA: u64 = 0x7000;
const RX_LENGTH: u32 = 2048;
const NET_HEADER: usize = 12;
const FRAME_MIN: usize = 60;
const SRC_IP: [u8; 4] = [10, 0, 2, 15];
const GW_IP: [u8; 4] = [10, 0, 2, 2];

fn send_bytes(bytes: &[u8]) {
    let _ = rt::write(bytes);
}

fn fail() -> ! {
    send_bytes(FAILED);
    rt::exit(1)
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
    wr(address, offset, (value >> 8) as u8);
    wr(address, offset + 1, value as u8);
}

fn print_hex(value: u8) {
    let digits = b"0123456789abcdef";
    let _ = rt::write(&[digits[(value >> 4) as usize]]);
    let _ = rt::write(&[digits[(value & 0xf) as usize]]);
}

fn print_mac(prefix: &[u8], mac: &[u8; 6]) {
    send_bytes(prefix);
    let mut index = 0usize;
    while index < 6 {
        print_hex(mac[index]);
        if index + 1 < 6 {
            let _ = rt::write(b":");
        }
        index += 1;
    }
    let _ = rt::write(b"\n");
}

fn wait_queue(transport: &Transport, queue: &VirtQueue, block: u32) -> bool {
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

fn finish_queue(transport: &Transport, queue: &mut VirtQueue, block: u32) -> bool {
    if queue.consume_used().is_none() {
        return false;
    }
    let status = transport.interrupt_status();
    if status != 0 {
        transport.interrupt_ack(status);
    }
    rt::device_irq_ack(block).is_ok()
}

fn submit_rx(transport: &Transport, queue: &mut VirtQueue, data_va: u64, data_pa: u64) -> bool {
    let buffer = Buffer {
        va: data_va,
        pa: data_pa,
        len: RX_LENGTH,
    };
    if !queue.submit_one(buffer, true) {
        return false;
    }
    transport.notify(0);
    true
}

fn send_frame(
    transport: &Transport,
    queue: &mut VirtQueue,
    block: u32,
    data_va: u64,
    data_pa: u64,
    length: usize,
) -> bool {
    let buffer = Buffer {
        va: data_va,
        pa: data_pa,
        len: length as u32,
    };
    if !queue.submit_one(buffer, false) {
        return false;
    }
    transport.notify(1);
    if !wait_queue(transport, queue, block) {
        return false;
    }
    finish_queue(transport, queue, block)
}

fn checksum(address: u64, offset: usize, length: usize) -> u16 {
    let mut sum = 0u32;
    let mut index = 0usize;
    while index + 1 < length {
        sum += ((rd(address, offset + index) as u32) << 8) | rd(address, offset + index + 1) as u32;
        index += 2;
    }
    if index < length {
        sum += (rd(address, offset + index) as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

fn zero(address: u64, length: usize) {
    let mut index = 0usize;
    while index < length {
        wr(address, index, 0);
        index += 1;
    }
}

fn build_arp_request(tx_va: u64, mac: &[u8; 6]) -> usize {
    zero(tx_va, 128);
    let frame = tx_va + NET_HEADER as u64;
    let mut index = 0usize;
    while index < 6 {
        wr(frame, index, 0xff);
        wr(frame, 6 + index, mac[index]);
        index += 1;
    }
    wr(frame, 12, 0x08);
    wr(frame, 13, 0x06);
    let arp = 14usize;
    wr16(frame, arp, 1);
    wr16(frame, arp + 2, 0x0800);
    wr(frame, arp + 4, 6);
    wr(frame, arp + 5, 4);
    wr16(frame, arp + 6, 1);
    index = 0;
    while index < 6 {
        wr(frame, arp + 8 + index, mac[index]);
        index += 1;
    }
    while index < 10 {
        wr(frame, arp + 8 + index, 0);
        index += 1;
    }
    index = 0;
    while index < 4 {
        wr(frame, arp + 14 + index, SRC_IP[index]);
        wr(frame, arp + 18 + index, 0);
        wr(frame, arp + 24 + index, GW_IP[index]);
        index += 1;
    }
    NET_HEADER + FRAME_MIN
}

fn build_icmp_request(tx_va: u64, mac: &[u8; 6], gateway_mac: &[u8; 6]) -> usize {
    zero(tx_va, 128);
    let frame = tx_va + NET_HEADER as u64;
    let mut index = 0usize;
    while index < 6 {
        wr(frame, index, gateway_mac[index]);
        wr(frame, 6 + index, mac[index]);
        index += 1;
    }
    wr(frame, 12, 0x08);
    wr(frame, 13, 0x00);
    let ip = 14usize;
    let payload = b"capax-net";
    let total = 20usize + 8 + payload.len();
    wr(frame, ip, 0x45);
    wr(frame, ip + 1, 0);
    wr16(frame, ip + 2, total as u16);
    wr16(frame, ip + 4, 0x1234);
    wr16(frame, ip + 6, 0x4000);
    wr(frame, ip + 8, 64);
    wr(frame, ip + 9, 1);
    wr16(frame, ip + 10, 0);
    index = 0;
    while index < 4 {
        wr(frame, ip + 12 + index, SRC_IP[index]);
        wr(frame, ip + 16 + index, GW_IP[index]);
        index += 1;
    }
    let ip_sum = checksum(tx_va, NET_HEADER + ip, 20);
    wr16(frame, ip + 10, ip_sum);
    let icmp = ip + 20;
    wr(frame, icmp, 8);
    wr(frame, icmp + 1, 0);
    wr16(frame, icmp + 4, 0x1234);
    wr16(frame, icmp + 6, 1);
    index = 0;
    while index < payload.len() {
        wr(frame, icmp + 8 + index, payload[index]);
        index += 1;
    }
    let icmp_sum = checksum(tx_va, NET_HEADER + icmp, 8 + payload.len());
    wr16(frame, icmp + 2, icmp_sum);
    NET_HEADER + FRAME_MIN
}

fn frame_ethertype(rx_va: u64) -> u16 {
    let frame = rx_va + NET_HEADER as u64;
    ((rd(frame, 12) as u16) << 8) | rd(frame, 13) as u16
}

fn parse_arp_reply(rx_va: u64) -> Option<[u8; 6]> {
    if frame_ethertype(rx_va) != 0x0806 {
        return None;
    }
    let frame = rx_va + NET_HEADER as u64;
    let arp = 14usize;
    if rd(frame, arp + 6) != 0 || rd(frame, arp + 7) != 2 {
        return None;
    }
    let mut source_ip = [0u8; 4];
    let mut index = 0usize;
    while index < 4 {
        source_ip[index] = rd(frame, arp + 14 + index);
        index += 1;
    }
    if source_ip != GW_IP {
        return None;
    }
    let mut mac = [0u8; 6];
    index = 0;
    while index < 6 {
        mac[index] = rd(frame, arp + 8 + index);
        index += 1;
    }
    Some(mac)
}

fn parse_icmp_reply(rx_va: u64) -> bool {
    if frame_ethertype(rx_va) != 0x0800 {
        return false;
    }
    let frame = rx_va + NET_HEADER as u64;
    let ip = 14usize;
    if rd(frame, ip + 9) != 1 {
        return false;
    }
    let mut source = [0u8; 4];
    let mut index = 0usize;
    while index < 4 {
        source[index] = rd(frame, ip + 12 + index);
        index += 1;
    }
    if source != GW_IP {
        return false;
    }
    rd(frame, ip + 20) == 0
}

fn arp_and_icmp(
    transport: &Transport,
    rx: &mut VirtQueue,
    tx: &mut VirtQueue,
    block: u32,
    rx_va: u64,
    rx_pa: u64,
    tx_va: u64,
    tx_pa: u64,
    mac: &[u8; 6],
) -> Option<[u8; 6]> {
    if !submit_rx(transport, rx, rx_va, rx_pa) {
        return None;
    }
    let length = build_arp_request(tx_va, mac);
    if !send_frame(transport, tx, block, tx_va, tx_pa, length) {
        return None;
    }
    let mut frames = 0usize;
    let gateway_mac = loop {
        if frames > 16 {
            return None;
        }
        frames += 1;
        if !wait_queue(transport, rx, block) || !finish_queue(transport, rx, block) {
            return None;
        }
        if frame_ethertype(rx_va) == 0x0806 {
            if let Some(found) = parse_arp_reply(rx_va) {
                break found;
            }
        }
        if !submit_rx(transport, rx, rx_va, rx_pa) {
            return None;
        }
    };
    send_bytes(ARP_OK);
    print_mac(GW_PREFIX, &gateway_mac);

    if !submit_rx(transport, rx, rx_va, rx_pa) {
        return None;
    }
    let length = build_icmp_request(tx_va, mac, &gateway_mac);
    if !send_frame(transport, tx, block, tx_va, tx_pa, length) {
        return None;
    }
    frames = 0;
    loop {
        if frames > 16 {
            return None;
        }
        frames += 1;
        if !wait_queue(transport, rx, block) || !finish_queue(transport, rx, block) {
            return None;
        }
        if parse_icmp_reply(rx_va) {
            break;
        }
        if !submit_rx(transport, rx, rx_va, rx_pa) {
            return None;
        }
    }
    send_bytes(ICMP_OK);
    Some(gateway_mac)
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
        Transport::pci_features(&config, NET_DEVICE_ID, VIRTIO_NET_F_MAC)
    } else {
        Transport::mmio_features(mmio_address, NET_DEVICE_ID, VIRTIO_NET_F_MAC)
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
    if transport
        .setup_queue(
            0,
            QUEUE_NUM,
            queue_pa + RX_DESC,
            queue_pa + RX_AVAIL,
            queue_pa + RX_USED,
        )
        .is_err()
    {
        fail();
    }
    if transport
        .setup_queue(
            1,
            QUEUE_NUM,
            queue_pa + TX_DESC,
            queue_pa + TX_AVAIL,
            queue_pa + TX_USED,
        )
        .is_err()
    {
        fail();
    }
    transport.driver_ok();
    let mut rx = VirtQueue::new(
        QUEUE_NUM,
        queue_va + RX_DESC,
        queue_va + RX_AVAIL,
        queue_va + RX_USED,
    );
    let mut tx = VirtQueue::new(
        QUEUE_NUM,
        queue_va + TX_DESC,
        queue_va + TX_AVAIL,
        queue_va + TX_USED,
    );
    send_bytes(QUEUES_OK);

    let mac_low = transport.config_read32(0);
    let mac_high = transport.config_read32(4);
    let mut mac = [0u8; 6];
    mac[0] = mac_low as u8;
    mac[1] = (mac_low >> 8) as u8;
    mac[2] = (mac_low >> 16) as u8;
    mac[3] = (mac_low >> 24) as u8;
    mac[4] = mac_high as u8;
    mac[5] = (mac_high >> 8) as u8;
    if mac.iter().all(|byte| *byte == 0) {
        mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    }
    print_mac(MAC_PREFIX, &mac);

    let rx_va = queue_va + RX_DATA;
    let rx_pa = queue_pa + RX_DATA;
    let tx_va = queue_va + TX_DATA;
    let tx_pa = queue_pa + TX_DATA;
    match arp_and_icmp(
        &transport, &mut rx, &mut tx, block, rx_va, rx_pa, tx_va, tx_pa, &mac,
    ) {
        Some(_) => {}
        None => fail(),
    }
    send_bytes(IO_OK);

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
