//! User-space virtio-net network stack service.
//!
//! Owns the virtio-net device and runs smoltcp over it. The startup path
//! performs a DHCP exchange and prints the configured address; the socket
//! control API is layered on the same interface.

#![no_std]
#![no_main]
#![feature(alloc_error_handler)]

extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use capax_runtime as rt;
use capax_virtio::{Buffer, PciConfig, Transport, VirtQueue};
use smoltcp::iface::{Config as IfaceConfig, Interface, SocketHandle, SocketSet};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::{dhcpv4, tcp, udp};
use smoltcp::time::Instant;
use smoltcp::wire::{EthernetAddress, IpAddress, IpCidr, IpEndpoint, Ipv4Address};

const HEAP_SIZE: usize = 256 * 1024;
const HEAP_ALIGN: usize = 16;
const HEAP_HEADER: usize = 32;

#[repr(align(16))]
#[allow(dead_code)]
struct HeapStorage([u8; HEAP_SIZE]);

static mut HEAP_STORAGE: HeapStorage = HeapStorage([0; HEAP_SIZE]);
static mut HEAP_FREE: usize = 0;

const TICK_STACK_SIZE: usize = 8192;
#[repr(C, align(16))]
struct TickStack([u8; TICK_STACK_SIZE]);
static mut TICK_STACK: TickStack = TickStack([0; TICK_STACK_SIZE]);
static TICK_REQUEST: AtomicU32 = AtomicU32::new(0);

extern "C" fn tick_thread() -> ! {
    loop {
        let request = TICK_REQUEST.load(Ordering::Relaxed);
        if request == 0 {
            break;
        }
        let tick = rt::Message::new(rt::MSG_NET_TICK);
        if rt::endpoint_send_blocking(request, &tick).is_err() {
            break;
        }
        let _ = rt::sleep_millis(1);
    }
    loop {
        let _ = rt::sleep_millis(1);
    }
}

#[repr(C)]
struct HeapBlock {
    size: usize,
    next: usize,
}

struct Heap;

unsafe impl Sync for Heap {}

unsafe fn heap_init() {
    let base = core::ptr::addr_of_mut!(HEAP_STORAGE) as *mut u8 as usize;
    let aligned = (base + HEAP_ALIGN - 1) & !(HEAP_ALIGN - 1);
    let block = aligned as *mut HeapBlock;
    (*block).size = HEAP_SIZE - (aligned - base);
    (*block).next = 0;
    HEAP_FREE = aligned;
}

unsafe impl core::alloc::GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: core::alloc::Layout) -> *mut u8 {
        if layout.align() > HEAP_ALIGN {
            return core::ptr::null_mut();
        }
        let size = core::cmp::max(layout.size(), 1);
        let mut needed = HEAP_HEADER + size;
        needed = (needed + HEAP_ALIGN - 1) & !(HEAP_ALIGN - 1);
        if HEAP_FREE == 0 {
            heap_init();
        }
        let mut previous = 0usize;
        let mut current = HEAP_FREE;
        while current != 0 {
            let block = current as *mut HeapBlock;
            if (*block).size >= needed {
                let next = (*block).next;
                if (*block).size - needed >= HEAP_HEADER + HEAP_ALIGN {
                    let remainder = current + needed;
                    let remainder_block = remainder as *mut HeapBlock;
                    (*remainder_block).size = (*block).size - needed;
                    (*remainder_block).next = next;
                    if previous == 0 {
                        HEAP_FREE = remainder;
                    } else {
                        (*(previous as *mut HeapBlock)).next = remainder;
                    }
                    (*block).size = needed;
                } else if previous == 0 {
                    HEAP_FREE = next;
                } else {
                    (*(previous as *mut HeapBlock)).next = next;
                }
                (*block).next = 0;
                return (current + HEAP_HEADER) as *mut u8;
            }
            previous = current;
            current = (*block).next;
        }
        core::ptr::null_mut()
    }

    unsafe fn dealloc(&self, pointer: *mut u8, _layout: core::alloc::Layout) {
        if pointer.is_null() {
            return;
        }
        let block_start = pointer as usize - HEAP_HEADER;
        let block = block_start as *mut HeapBlock;
        let size = (*block).size;
        let mut previous = 0usize;
        let mut current = HEAP_FREE;
        while current != 0 && current < block_start {
            previous = current;
            current = (*(current as *mut HeapBlock)).next;
        }
        (*block).next = current;
        if previous == 0 {
            HEAP_FREE = block_start;
        } else {
            (*(previous as *mut HeapBlock)).next = block_start;
        }
        if current != 0 && block_start + size == current {
            (*block).size += (*(current as *mut HeapBlock)).size;
            (*block).next = (*(current as *mut HeapBlock)).next;
        }
        if previous != 0 && previous + (*(previous as *mut HeapBlock)).size == block_start {
            (*(previous as *mut HeapBlock)).size += (*block).size;
            (*(previous as *mut HeapBlock)).next = (*block).next;
        }
    }
}

#[global_allocator]
static HEAP_ALLOCATOR: Heap = Heap;

#[alloc_error_handler]
fn allocation_failed(_layout: core::alloc::Layout) -> ! {
    send_bytes(b"capax-net: out of memory\n");
    loop {}
}

static START: &[u8] = b"capax-net: start\n";
static MAPPED: &[u8] = b"capax-net: device mapped\n";
static MMIO_OK: &[u8] = b"capax-net: virtio mmio ok\n";
static PCI_OK: &[u8] = b"capax-net: virtio pci ok\n";
static QUEUES_OK: &[u8] = b"capax-net: rx/tx queues ok\n";
static MAC_PREFIX: &[u8] = b"capax-net: mac ";
static STACK_OK: &[u8] = b"capax-net: stack ready\n";
static DHCP_PREFIX: &[u8] = b"capax-net: dhcp ";
static IO_OK: &[u8] = b"capax-net: io ok\n";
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

struct NetState {
    transport: Transport,
    rx: VirtQueue,
    tx: VirtQueue,
    block: u32,
    rx_va: u64,
    rx_pa: u64,
    tx_va: u64,
    tx_pa: u64,
}

static mut NET: Option<NetState> = None;
static mut NET_SHARED: u64 = 0;

const MAX_NET_SOCKETS: usize = 8;

#[derive(Clone, Copy)]
struct NetSocket {
    used: bool,
    kind: u8,
    handle: Option<SocketHandle>,
    peer: Option<IpEndpoint>,
    local_port: u16,
    listening: bool,
    read_closed: bool,
}

const EMPTY_NET_SOCKET: NetSocket = NetSocket {
    used: false,
    kind: 0,
    handle: None,
    peer: None,
    local_port: 0,
    listening: false,
    read_closed: false,
};

fn net_shared() -> &'static mut [u8; 4096] {
    unsafe { &mut *(NET_SHARED as *mut [u8; 4096]) }
}

fn send_bytes(bytes: &[u8]) {
    let _ = rt::write(bytes);
}

fn fail() -> ! {
    send_bytes(FAILED);
    rt::exit(1)
}

fn rd(address: u64, offset: usize) -> u8 {
    unsafe { (address as *const u8).add(offset).read_volatile() }
}

fn wr(address: u64, offset: usize, value: u8) {
    unsafe {
        (address as *mut u8).add(offset).write_volatile(value);
    }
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

fn print_ip(prefix: &[u8], ip: &[u8; 4], suffix: &[u8]) {
    send_bytes(prefix);
    let mut index = 0usize;
    while index < 4 {
        let mut value = ip[index];
        let mut divisor = 100u32;
        let mut started = false;
        while divisor > 0 {
            let digit = (value as u32 / divisor) as u8;
            value = (value as u32 % divisor) as u8;
            if digit != 0 || started || divisor == 1 {
                let _ = rt::write(&[b'0' + digit]);
                started = true;
            }
            divisor /= 10;
        }
        if index + 1 < 4 {
            let _ = rt::write(b".");
        }
        index += 1;
    }
    send_bytes(suffix);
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

fn submit_rx(state: &mut NetState) -> bool {
    if state.rx.in_flight() {
        return true;
    }
    let buffer = Buffer {
        va: state.rx_va,
        pa: state.rx_pa,
        len: RX_LENGTH,
    };
    if !state.rx.submit_one(buffer, true) {
        return false;
    }
    state.transport.notify(0);
    true
}

fn send_frame(frame: &[u8]) -> bool {
    unsafe {
        let state = match NET.as_mut() {
            Some(state) => state,
            None => return false,
        };
        if state.tx.in_flight() || frame.len() + NET_HEADER > RX_LENGTH as usize {
            return false;
        }
        let mut index = 0usize;
        while index < NET_HEADER {
            wr(state.tx_va, index, 0);
            index += 1;
        }
        index = 0;
        while index < frame.len() {
            wr(state.tx_va, NET_HEADER + index, frame[index]);
            index += 1;
        }
        let buffer = Buffer {
            va: state.tx_va,
            pa: state.tx_pa,
            len: (NET_HEADER + frame.len()) as u32,
        };
        if !state.tx.submit_one(buffer, false) {
            return false;
        }
        state.transport.notify(1);
        if !wait_queue(&state.transport, &state.tx, state.block) {
            return false;
        }
        finish_queue(&state.transport, &mut state.tx, state.block)
    }
}

fn receive_frame() -> Option<Vec<u8>> {
    unsafe {
        let state = NET.as_mut()?;
        if !state.rx.used_pending() {
            return None;
        }
        let (_, length) = state.rx.consume_used()?;
        if length <= NET_HEADER as u32 {
            let _ = submit_rx(state);
            return None;
        }
        let frame_length = core::cmp::min((length as usize) - NET_HEADER, RX_LENGTH as usize);
        let mut frame = vec![0u8; frame_length];
        let mut index = 0usize;
        while index < frame_length {
            frame[index] = rd(state.rx_va + NET_HEADER as u64, index);
            index += 1;
        }
        if !submit_rx(state) {
            return None;
        }
        Some(frame)
    }
}

fn net_reply(reply: u32, status: u32, value: u32) {
    let mut message = rt::Message::new(rt::MSG_NET_REPLY);
    message.words[0] = status;
    message.words[1] = value;
    message.len = 2;
    let _ = rt::endpoint_send_blocking(reply, &message);
}

fn net_reply2(reply: u32, status: u32, value: u32, value2: u32) {
    let mut message = rt::Message::new(rt::MSG_NET_REPLY);
    message.words[0] = status;
    message.words[1] = value;
    message.words[2] = value2;
    message.len = 3;
    let _ = rt::endpoint_send_blocking(reply, &message);
}

fn net_reply3(reply: u32, status: u32, value: u32, value2: u32, value3: u32) {
    let mut message = rt::Message::new(rt::MSG_NET_REPLY);
    message.words[0] = status;
    message.words[1] = value;
    message.words[2] = value2;
    message.words[3] = value3;
    message.len = 4;
    let _ = rt::endpoint_send_blocking(reply, &message);
}

fn find_socket(clients: &mut [NetSocket; MAX_NET_SOCKETS], id: u32) -> Option<&mut NetSocket> {
    let index = id as usize;
    if index >= MAX_NET_SOCKETS {
        return None;
    }
    if !clients[index].used {
        return None;
    }
    Some(&mut clients[index])
}

fn alloc_socket(
    sockets: &mut SocketSet<'static>,
    clients: &mut [NetSocket; MAX_NET_SOCKETS],
    kind: u8,
) -> Option<u32> {
    let mut index = 0usize;
    while index < MAX_NET_SOCKETS && clients[index].used {
        index += 1;
    }
    if index >= MAX_NET_SOCKETS {
        return None;
    }
    let handle = match kind {
        1 => {
            let socket = tcp::Socket::new(
                tcp::SocketBuffer::new(alloc::vec![0u8; 2048]),
                tcp::SocketBuffer::new(alloc::vec![0u8; 2048]),
            );
            sockets.add(socket)
        }
        2 => {
            let socket = udp::Socket::new(
                udp::PacketBuffer::new(
                    alloc::vec![udp::PacketMetadata::EMPTY; 4],
                    alloc::vec![0u8; 2048],
                ),
                udp::PacketBuffer::new(
                    alloc::vec![udp::PacketMetadata::EMPTY; 4],
                    alloc::vec![0u8; 2048],
                ),
            );
            sockets.add(socket)
        }
        _ => return None,
    };
    clients[index] = NetSocket {
        used: true,
        kind,
        handle: Some(handle),
        peer: None,
        local_port: 49152 + index as u16,
        listening: false,
        read_closed: false,
    };
    Some(index as u32)
}

fn ipv4_from_word(word: u32) -> Ipv4Address {
    Ipv4Address::new(
        ((word >> 24) & 0xff) as u8,
        ((word >> 16) & 0xff) as u8,
        ((word >> 8) & 0xff) as u8,
        (word & 0xff) as u8,
    )
}

fn ipv4_word(address: Ipv4Address) -> u32 {
    u32::from_be_bytes(address.0)
}

fn handle_net_request(
    message: &rt::Message,
    reply: u32,
    iface: &mut Interface,
    device: &mut NetDevice,
    sockets: &mut SocketSet<'static>,
    clients: &mut [NetSocket; MAX_NET_SOCKETS],
) {
    if message.tag == rt::MSG_NET_SOCKET {
        let kind = message.words[0] as u8;
        match alloc_socket(sockets, clients, kind) {
            Some(identifier) => net_reply(reply, 0, identifier),
            None => net_reply(reply, 1, 0),
        }
        return;
    }
    if message.tag == rt::MSG_NET_CLOSE {
        let identifier = message.words[0];
        if let Some(client) = find_socket(clients, identifier) {
            if let Some(handle) = client.handle {
                if client.kind == 1 {
                    let _ = sockets.get_mut::<tcp::Socket>(handle).close();
                }
                let _ = sockets.remove(handle);
            }
            client.used = false;
            client.handle = None;
            net_reply(reply, 0, 0);
        } else {
            net_reply(reply, 1, 0);
        }
        return;
    }
    if message.tag == rt::MSG_NET_BIND {
        let identifier = message.words[0];
        let requested = message.words[1] as u16;
        let mut found = false;
        let mut kind = 0u8;
        let mut handle = None;
        let mut local_port = 0u16;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            kind = client.kind;
            handle = client.handle;
            local_port = client.local_port;
        }
        if !found || handle.is_none() || (kind != 1 && kind != 2) {
            net_reply(reply, 1, 0);
            return;
        }
        let handle = handle.unwrap();
        let port = if requested == 0 {
            local_port
        } else {
            requested
        };
        if kind == 1 {
            let state = sockets.get_mut::<tcp::Socket>(handle).state();
            if state != tcp::State::Closed && state != tcp::State::Listen {
                net_reply(reply, 1, 0);
                return;
            }
            let mut conflict = false;
            let mut index = 0usize;
            while index < MAX_NET_SOCKETS {
                if index as u32 != identifier
                    && clients[index].used
                    && clients[index].kind == 1
                    && clients[index].listening
                    && clients[index].local_port == port
                {
                    conflict = true;
                    break;
                }
                index += 1;
            }
            if conflict {
                net_reply(reply, 1, 0);
                return;
            }
            if let Some(client) = find_socket(clients, identifier) {
                client.local_port = port;
            }
            net_reply(reply, 0, 0);
            return;
        }
        let socket = sockets.get_mut::<udp::Socket>(handle);
        if socket.is_open() {
            if requested != 0 && requested != local_port {
                net_reply(reply, 1, 0);
                return;
            }
        } else if socket.bind(port).is_err() {
            net_reply(reply, 1, 0);
            return;
        }
        if let Some(client) = find_socket(clients, identifier) {
            client.local_port = port;
        }
        net_reply(reply, 0, 0);
        return;
    }
    if message.tag == rt::MSG_NET_LISTEN {
        let identifier = message.words[0];
        let mut found = false;
        let mut kind = 0u8;
        let mut handle = None;
        let mut port = 0u16;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            kind = client.kind;
            handle = client.handle;
            port = client.local_port;
        }
        if !found || kind != 1 || handle.is_none() || port == 0 {
            net_reply(reply, 1, 0);
            return;
        }
        let handle = handle.unwrap();
        let state = sockets.get_mut::<tcp::Socket>(handle).state();
        if state == tcp::State::Listen {
            if let Some(client) = find_socket(clients, identifier) {
                client.listening = true;
            }
            net_reply(reply, 0, 0);
            return;
        }
        if state != tcp::State::Closed {
            net_reply(reply, 1, 0);
            return;
        }
        if sockets.get_mut::<tcp::Socket>(handle).listen(port).is_err() {
            net_reply(reply, 1, 0);
            return;
        }
        if let Some(client) = find_socket(clients, identifier) {
            client.listening = true;
        }
        let now = Instant::from_millis(rt::monotonic_millis() as i64);
        iface.poll(now, device, sockets);
        net_reply(reply, 0, 0);
        return;
    }
    if message.tag == rt::MSG_NET_ACCEPT {
        let identifier = message.words[0];
        let mut found = false;
        let mut handle = None;
        let mut port = 0u16;
        let mut listening = false;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            handle = client.handle;
            port = client.local_port;
            listening = client.listening && client.kind == 1;
        }
        if !found || !listening || handle.is_none() {
            net_reply(reply, 1, 0);
            return;
        }
        let listener_handle = handle.unwrap();
        let now = Instant::from_millis(rt::monotonic_millis() as i64);
        iface.poll(now, device, sockets);
        let state = sockets.get_mut::<tcp::Socket>(listener_handle).state();
        if state != tcp::State::Established {
            // The service is single threaded; report WouldBlock and let the
            // POSIX/C accept client retry without blocking other sockets.
            net_reply(reply, 2, 0);
            return;
        }
        let remote = match sockets
            .get_mut::<tcp::Socket>(listener_handle)
            .remote_endpoint()
        {
            Some(remote) => remote,
            None => {
                net_reply(reply, 1, 0);
                return;
            }
        };
        let mut free = None;
        let mut index = 0usize;
        while index < MAX_NET_SOCKETS {
            if !clients[index].used {
                free = Some(index);
                break;
            }
            index += 1;
        }
        let Some(free_index) = free else {
            net_reply(reply, 1, 0);
            return;
        };
        let new_socket = tcp::Socket::new(
            tcp::SocketBuffer::new(alloc::vec![0u8; 2048]),
            tcp::SocketBuffer::new(alloc::vec![0u8; 2048]),
        );
        let new_handle = sockets.add(new_socket);
        if sockets
            .get_mut::<tcp::Socket>(new_handle)
            .listen(port)
            .is_err()
        {
            let _ = sockets.remove(new_handle);
            net_reply(reply, 1, 0);
            return;
        }
        clients[free_index] = NetSocket {
            used: true,
            kind: 1,
            handle: Some(listener_handle),
            peer: Some(remote),
            local_port: port,
            listening: false,
            read_closed: false,
        };
        if let Some(client) = find_socket(clients, identifier) {
            client.handle = Some(new_handle);
            client.listening = true;
            client.peer = None;
        }
        let now = Instant::from_millis(rt::monotonic_millis() as i64);
        iface.poll(now, device, sockets);
        let IpAddress::Ipv4(remote_address) = remote.addr;
        net_reply3(
            reply,
            0,
            free_index as u32,
            ipv4_word(remote_address),
            remote.port as u32,
        );
        return;
    }
    if message.tag == rt::MSG_NET_NAME {
        let identifier = message.words[0];
        let want_peer = message.words[1] != 0;
        let mut local_ip = Ipv4Address::UNSPECIFIED;
        if let Some(IpCidr::Ipv4(cidr)) = iface.ip_addrs().first().copied() {
            local_ip = cidr.address();
        }
        let mut found = false;
        let mut kind = 0u8;
        let mut handle = None;
        let mut local_port = 0u16;
        let mut peer = None;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            kind = client.kind;
            handle = client.handle;
            local_port = client.local_port;
            peer = client.peer;
        }
        if !found || handle.is_none() {
            net_reply2(reply, 1, 0, 0);
            return;
        }
        let handle = handle.unwrap();
        let endpoint: Option<(IpAddress, u16)> = if kind == 1 {
            let socket = sockets.get_mut::<tcp::Socket>(handle);
            if want_peer {
                socket
                    .remote_endpoint()
                    .map(|endpoint| (endpoint.addr, endpoint.port))
            } else if let Some(endpoint) = socket.local_endpoint() {
                Some((endpoint.addr, endpoint.port))
            } else {
                Some((IpAddress::Ipv4(local_ip), local_port))
            }
        } else if want_peer {
            peer.map(|endpoint| (endpoint.addr, endpoint.port))
        } else {
            let socket = sockets.get_mut::<udp::Socket>(handle);
            let endpoint = socket.endpoint();
            let port = if endpoint.port != 0 {
                endpoint.port
            } else {
                local_port
            };
            Some((endpoint.addr.unwrap_or(IpAddress::Ipv4(local_ip)), port))
        };
        match endpoint {
            Some((IpAddress::Ipv4(address), port)) => {
                net_reply3(reply, 0, ipv4_word(address), port as u32, 0);
            }
            _ => net_reply2(reply, 1, 0, 0),
        }
        return;
    }
    if message.tag == rt::MSG_NET_SHUTDOWN {
        let identifier = message.words[0];
        let how = message.words[1];
        let mut found = false;
        let mut kind = 0u8;
        let mut handle = None;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            kind = client.kind;
            handle = client.handle;
        }
        if !found || kind != 1 || handle.is_none() || how > 2 {
            net_reply(reply, 1, 0);
            return;
        }
        let handle = handle.unwrap();
        let state = sockets.get_mut::<tcp::Socket>(handle).state();
        if state == tcp::State::Listen
            || state == tcp::State::Closed
            || state == tcp::State::TimeWait
        {
            net_reply(reply, 1, 0);
            return;
        }
        if how == 1 || how == 2 {
            sockets.get_mut::<tcp::Socket>(handle).close();
        }
        if how == 0 || how == 2 {
            if let Some(client) = find_socket(clients, identifier) {
                client.read_closed = true;
            }
        }
        let now = Instant::from_millis(rt::monotonic_millis() as i64);
        iface.poll(now, device, sockets);
        net_reply(reply, 0, 0);
        return;
    }
    if message.tag == rt::MSG_NET_POLL {
        let identifier = message.words[0];
        let mut found = false;
        let mut kind = 0u8;
        let mut handle = None;
        let mut listening = false;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            kind = client.kind;
            handle = client.handle;
            listening = client.listening && client.kind == 1;
        }
        if !found || handle.is_none() {
            net_reply2(reply, 1, 0, 0);
            return;
        }
        let now = Instant::from_millis(rt::monotonic_millis() as i64);
        iface.poll(now, device, sockets);
        let handle = handle.unwrap();
        let mut ready = 0u32;
        if kind == 1 {
            let socket = sockets.get_mut::<tcp::Socket>(handle);
            if listening {
                if socket.state() == tcp::State::Established {
                    ready |= 1;
                }
            } else {
                if socket.can_recv() || !socket.may_recv() {
                    ready |= 1;
                }
                if socket.can_send() {
                    ready |= 4;
                }
            }
        } else {
            let socket = sockets.get_mut::<udp::Socket>(handle);
            if socket.can_recv() {
                ready |= 1;
            }
            if socket.can_send() {
                ready |= 4;
            }
        }
        net_reply2(reply, 0, ready, 0);
        return;
    }
    if message.tag == rt::MSG_NET_SENDTO {
        let identifier = message.words[0];
        let address = ipv4_from_word(message.words[1]);
        let port = message.words[2] as u16;
        let length = core::cmp::min(message.words[3] as usize, 4096);
        let mut found = false;
        let mut kind = 0u8;
        let mut handle = None;
        let mut local_port = 0u16;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            kind = client.kind;
            handle = client.handle;
            local_port = client.local_port;
        }
        if !found || handle.is_none() || kind != 2 {
            net_reply(reply, 1, 0);
            return;
        }
        let handle = handle.unwrap();
        let endpoint = (IpAddress::Ipv4(address), port);
        let socket = sockets.get_mut::<udp::Socket>(handle);
        if !socket.is_open() && socket.bind(local_port).is_err() {
            net_reply(reply, 1, 0);
            return;
        }
        if socket
            .send_slice(&net_shared()[..length], endpoint)
            .is_err()
        {
            net_reply(reply, 1, 0);
            return;
        }
        let now = Instant::from_millis(rt::monotonic_millis() as i64);
        iface.poll(now, device, sockets);
        net_reply(reply, 0, length as u32);
        return;
    }
    if message.tag == rt::MSG_NET_CONNECT {
        let identifier = message.words[0];
        let address = ipv4_from_word(message.words[1]);
        let port = message.words[2] as u16;
        let mut found = false;
        let mut kind = 0u8;
        let mut handle = None;
        let mut local_port = 0u16;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            kind = client.kind;
            handle = client.handle;
            local_port = client.local_port;
        }
        if !found || handle.is_none() {
            net_reply(reply, 1, 0);
            return;
        }
        let handle = handle.unwrap();
        let remote = (IpAddress::Ipv4(address), port);
        if kind == 2 {
            let socket = sockets.get_mut::<udp::Socket>(handle);
            if !socket.is_open() && socket.bind(local_port).is_err() {
                net_reply(reply, 1, 0);
                return;
            }
            if let Some(client) = find_socket(clients, identifier) {
                client.peer = Some(IpEndpoint::new(IpAddress::Ipv4(address), port));
            }
            net_reply(reply, 0, 0);
            return;
        }
        {
            let cx = iface.context();
            let socket = sockets.get_mut::<tcp::Socket>(handle);
            if socket.connect(cx, remote, local_port).is_err() {
                net_reply(reply, 1, 0);
                return;
            }
        }
        let start = rt::monotonic_millis();
        loop {
            let now = Instant::from_millis(rt::monotonic_millis() as i64);
            iface.poll(now, device, sockets);
            let state = sockets.get_mut::<tcp::Socket>(handle).state();
            if state == tcp::State::Established {
                net_reply(reply, 0, 0);
                return;
            }
            if state == tcp::State::Closed || state == tcp::State::TimeWait {
                net_reply(reply, 1, 0);
                return;
            }
            if rt::monotonic_millis().saturating_sub(start) > 10_000 {
                net_reply(reply, 1, 0);
                return;
            }
            core::hint::spin_loop();
        }
    }
    if message.tag == rt::MSG_NET_SEND {
        let identifier = message.words[0];
        let length = core::cmp::min(message.words[1] as usize, 4096);
        let mut found = false;
        let mut kind = 0u8;
        let mut handle = None;
        let mut peer = None;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            kind = client.kind;
            handle = client.handle;
            peer = client.peer;
        }
        if !found || handle.is_none() {
            net_reply(reply, 1, 0);
            return;
        }
        let handle = handle.unwrap();
        let data = &net_shared()[..length];
        if kind == 2 {
            let endpoint = match peer {
                Some(endpoint) => endpoint,
                None => {
                    net_reply(reply, 1, 0);
                    return;
                }
            };
            let socket = sockets.get_mut::<udp::Socket>(handle);
            if socket.send_slice(data, endpoint).is_err() {
                net_reply(reply, 1, 0);
                return;
            }
            let now = Instant::from_millis(rt::monotonic_millis() as i64);
            iface.poll(now, device, sockets);
            net_reply(reply, 0, length as u32);
            return;
        }
        {
            let socket = sockets.get_mut::<tcp::Socket>(handle);
            if !socket.may_send() {
                net_reply(reply, 1, 0);
                return;
            }
        }
        let start = rt::monotonic_millis();
        loop {
            let sent = {
                let socket = sockets.get_mut::<tcp::Socket>(handle);
                if socket.can_send() {
                    match socket.send_slice(data) {
                        Ok(count) => count,
                        Err(_) => 0,
                    }
                } else {
                    0
                }
            };
            if sent > 0 {
                let now = Instant::from_millis(rt::monotonic_millis() as i64);
                iface.poll(now, device, sockets);
                net_reply(reply, 0, sent as u32);
                return;
            }
            let now = Instant::from_millis(rt::monotonic_millis() as i64);
            iface.poll(now, device, sockets);
            if rt::monotonic_millis().saturating_sub(start) > 10_000 {
                net_reply(reply, 1, 0);
                return;
            }
            core::hint::spin_loop();
        }
    }
    if message.tag == rt::MSG_NET_RECV {
        let identifier = message.words[0];
        let maximum = core::cmp::min(message.words[1] as usize, 4096);
        let mut found = false;
        let mut kind = 0u8;
        let mut handle = None;
        let mut read_closed = false;
        if let Some(client) = find_socket(clients, identifier) {
            found = true;
            kind = client.kind;
            handle = client.handle;
            read_closed = client.read_closed;
        }
        if !found || handle.is_none() || maximum == 0 {
            net_reply2(reply, 1, 0, 0);
            return;
        }
        if read_closed {
            net_reply2(reply, 0, 0, 0);
            return;
        }
        let handle = handle.unwrap();
        let start = rt::monotonic_millis();
        loop {
            let now = Instant::from_millis(rt::monotonic_millis() as i64);
            iface.poll(now, device, sockets);
            if kind == 2 {
                let result = {
                    let socket = sockets.get_mut::<udp::Socket>(handle);
                    if socket.can_recv() {
                        if let Ok((count, meta)) = socket.recv_slice(&mut net_shared()[..maximum]) {
                            Some((count, meta.endpoint))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                };
                if let Some((count, endpoint)) = result {
                    let IpAddress::Ipv4(address) = endpoint.addr;
                    let address_word = ipv4_word(address);
                    net_reply3(reply, 0, count as u32, address_word, endpoint.port as u32);
                    return;
                }
            } else {
                let done = {
                    let socket = sockets.get_mut::<tcp::Socket>(handle);
                    if socket.can_recv() {
                        match socket.recv_slice(&mut net_shared()[..maximum]) {
                            Ok(count) => Some((count, true)),
                            Err(_) => Some((0, true)),
                        }
                    } else if !socket.may_recv() {
                        Some((0, true))
                    } else {
                        None
                    }
                };
                if let Some((count, _)) = done {
                    net_reply(reply, 0, count as u32);
                    return;
                }
            }
            if rt::monotonic_millis().saturating_sub(start) > 10_000 {
                net_reply(reply, 1, 0);
                return;
            }
            core::hint::spin_loop();
        }
    }
    net_reply(reply, 1, 0);
}

struct NetRx {
    frame: Vec<u8>,
}

impl RxToken for NetRx {
    fn consume<R, F>(self, f: F) -> R
    where
        F: FnOnce(&mut [u8]) -> R,
    {
        let mut frame = self.frame;
        f(&mut frame)
    }
}

struct NetTx;

impl TxToken for NetTx {
    fn consume<R, F>(self, len: usize, f: F) -> R
    where
        F: FnOnce(&mut [u8]) -> R,
    {
        let mut frame = vec![0u8; len];
        let result = f(&mut frame);
        let _ = send_frame(&frame);
        result
    }
}

struct NetDevice;

impl Device for NetDevice {
    type RxToken<'a> = NetRx;
    type TxToken<'a> = NetTx;

    fn receive(&mut self, _timestamp: Instant) -> Option<(NetRx, NetTx)> {
        receive_frame().map(|frame| (NetRx { frame }, NetTx))
    }

    fn transmit(&mut self, _timestamp: Instant) -> Option<NetTx> {
        Some(NetTx)
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut capabilities = DeviceCapabilities::default();
        capabilities.medium = Medium::Ethernet;
        capabilities.max_transmission_unit = 1514;
        capabilities.max_burst_size = Some(1);
        capabilities
    }
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let block = rt::BOOTSTRAP_CAP0;
    let request = rt::BOOTSTRAP_CAP1;
    let reply = rt::BOOTSTRAP_CAP2;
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
    let rx = VirtQueue::new(
        QUEUE_NUM,
        queue_va + RX_DESC,
        queue_va + RX_AVAIL,
        queue_va + RX_USED,
    );
    let tx = VirtQueue::new(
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

    let state = NetState {
        transport,
        rx,
        tx,
        block,
        rx_va: queue_va + RX_DATA,
        rx_pa: queue_pa + RX_DATA,
        tx_va: queue_va + TX_DATA,
        tx_pa: queue_pa + TX_DATA,
    };
    unsafe {
        NET = Some(state);
    }
    unsafe {
        if let Some(state) = NET.as_mut() {
            if !submit_rx(state) {
                fail();
            }
        }
    }

    let mut device = NetDevice;
    let mut config = IfaceConfig::new(EthernetAddress(mac).into());
    config.random_seed = rt::monotonic_ticks().unwrap_or(0);
    let now = Instant::from_millis(rt::monotonic_millis() as i64);
    let mut iface = Interface::new(config, &mut device, now);
    let mut sockets = SocketSet::new(Vec::new());
    let dhcp_handle = sockets.add(dhcpv4::Socket::new());
    let start = rt::monotonic_millis();
    let mut configured = false;
    while !configured {
        let now = Instant::from_millis(rt::monotonic_millis() as i64);
        iface.poll(now, &mut device, &mut sockets);
        match sockets.get_mut::<dhcpv4::Socket>(dhcp_handle).poll() {
            Some(dhcpv4::Event::Configured(config)) => {
                let address = config.address;
                let router = config.router;
                iface.update_ip_addrs(|addrs| {
                    addrs.clear();
                    let _ = addrs.push(IpCidr::Ipv4(address));
                });
                if let Some(router) = router {
                    let _ = iface.routes_mut().add_default_ipv4_route(router);
                }
                print_ip(DHCP_PREFIX, &address.address().0, b"\n");
                configured = true;
            }
            Some(dhcpv4::Event::Deconfigured) => {
                iface.update_ip_addrs(|addrs| addrs.clear());
            }
            None => {}
        }
        if !configured && rt::monotonic_millis().saturating_sub(start) > 15_000 {
            fail();
        }
        core::hint::spin_loop();
    }
    send_bytes(STACK_OK);
    send_bytes(IO_OK);

    let attach = match rt::endpoint_recv_cap_blocking(request) {
        Ok(received) if received.message.tag == rt::MSG_NET_ATTACH && received.capability != 0 => {
            received
        }
        _ => fail(),
    };
    let shared_address = match rt::shared_map(attach.capability) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    unsafe {
        NET_SHARED = shared_address;
    }
    let mut ack = rt::Message::new(rt::MSG_NET_REPLY);
    ack.words[0] = 0;
    ack.len = 1;
    if rt::endpoint_send_blocking(reply, &ack).is_err() {
        fail();
    }
    let mut clients = [EMPTY_NET_SOCKET; MAX_NET_SOCKETS];
    TICK_REQUEST.store(request, Ordering::Relaxed);
    let mut event_driven = false;
    if rt::endpoint_send(request, &rt::Message::new(rt::MSG_NET_TICK)).is_ok() {
        let stack_top = unsafe {
            core::ptr::addr_of_mut!(TICK_STACK) as u64 + TICK_STACK_SIZE as u64
        };
        if rt::thread_create(tick_thread as usize as u64, stack_top, 0).is_ok() {
            event_driven = true;
        }
    }
    if event_driven {
        loop {
            let message = match rt::endpoint_recv_blocking(request) {
                Ok(message) => message,
                Err(_) => fail(),
            };
            let now = Instant::from_millis(rt::monotonic_millis() as i64);
            iface.poll(now, &mut device, &mut sockets);
            if message.tag == rt::MSG_NET_TICK {
                continue;
            }
            handle_net_request(
                &message,
                reply,
                &mut iface,
                &mut device,
                &mut sockets,
                &mut clients,
            );
            let now = Instant::from_millis(rt::monotonic_millis() as i64);
            iface.poll(now, &mut device, &mut sockets);
        }
    }
    TICK_REQUEST.store(0, Ordering::Relaxed);
    loop {
        let mut worked = false;
        let now = Instant::from_millis(rt::monotonic_millis() as i64);
        iface.poll(now, &mut device, &mut sockets);
        match rt::endpoint_recv(request) {
            Ok(message) => {
                worked = true;
                handle_net_request(
                    &message,
                    reply,
                    &mut iface,
                    &mut device,
                    &mut sockets,
                    &mut clients,
                );
            }
            Err(rt::ERROR_WOULD_BLOCK) => {}
            Err(_) => fail(),
        }
        if !worked {
            let _ = rt::sleep_millis(1);
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
