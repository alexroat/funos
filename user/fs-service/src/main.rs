//! M4b FUNOFS v1 filesystem service.
//!
//! A separate user-space service owns the filesystem format on top of the
//! block service. Its bootstrap capabilities are block request (cap0), block
//! reply (cap1), filesystem request (cap2) and filesystem reply (cap3). One
//! shared page is attached to the block service and the shell, so file
//! contents cross service boundaries through a capability and never through
//! kernel filesystem code. Request and reply endpoints are distinct: a peer
//! never receives its own messages.
//!
//! On-disk format: sector 0 is a superblock; 16 fixed 28-byte entries follow a
//! 16-byte header. Each entry stores a 16-byte name, a 512-byte-file size, a
//! used flag and a name length. Entry i's data is always sector 1+i.

#![no_std]
#![no_main]

use funos_runtime as rt;

static START: &[u8] = b"funos-fs: start\n";
static READY: &[u8] = b"funos-fs: ready\n";
static MOUNTED: &[u8] = b"funos-fs: mounted\n";
static FAILED: &[u8] = b"funos-fs: failed\n";

const MAGIC: [u8; 8] = *b"FUNOFS01";
const VERSION: u32 = 1;
const SUPERBLOCK_BYTES: usize = 512;
const ENTRIES: usize = 16;
const ENTRY_BASE: usize = 16;
const ENTRY_SIZE: usize = 28;
const MAX_NAME: usize = 16;
const MAX_FILE: usize = 512;

static mut SUPERBLOCK: [u8; SUPERBLOCK_BYTES] = [0; SUPERBLOCK_BYTES];
static mut SHARED_VA: u64 = 0;

fn send_bytes(bytes: &[u8]) {
    let _ = rt::write(bytes);
}

fn fail() -> ! {
    send_bytes(FAILED);
    rt::exit(1)
}

fn superblock() -> &'static mut [u8; SUPERBLOCK_BYTES] {
    // SAFETY: the filesystem service is single-threaded and all access is
    // through this function; no references survive across calls.
    unsafe { &mut *core::ptr::addr_of_mut!(SUPERBLOCK) }
}

fn shared() -> &'static mut [u8; 4096] {
    // SAFETY: SHARED_VA is the service's one-page shared mapping, installed
    // before any filesystem request is served.
    unsafe { &mut *(SHARED_VA as *mut [u8; 4096]) }
}

fn read_u32(data: &[u8], offset: usize) -> u32 {
    (data[offset] as u32)
        | ((data[offset + 1] as u32) << 8)
        | ((data[offset + 2] as u32) << 16)
        | ((data[offset + 3] as u32) << 24)
}

fn write_u32(data: &mut [u8], offset: usize, value: u32) {
    data[offset] = (value & 0xff) as u8;
    data[offset + 1] = ((value >> 8) & 0xff) as u8;
    data[offset + 2] = ((value >> 16) & 0xff) as u8;
    data[offset + 3] = ((value >> 24) & 0xff) as u8;
}

fn entry_offset(index: usize) -> usize {
    ENTRY_BASE + index * ENTRY_SIZE
}

fn entry_used(index: usize) -> bool {
    let sb = superblock();
    read_u32(sb, entry_offset(index) + 20) != 0
}

fn find_file(name: &[u8]) -> Option<(usize, u32)> {
    let sb = superblock();
    let mut index = 0usize;
    while index < ENTRIES {
        let base = entry_offset(index);
        if read_u32(sb, base + 20) != 0 {
            let length = read_u32(sb, base + 24) as usize;
            if length == name.len() && &sb[base..base + name.len()] == name {
                return Some((index, read_u32(sb, base + 16)));
            }
        }
        index += 1;
    }
    None
}

fn free_entry() -> Option<usize> {
    let mut index = 0usize;
    while index < ENTRIES {
        if !entry_used(index) {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn write_entry(index: usize, name: &[u8], size: u32) {
    let sb = superblock();
    let base = entry_offset(index);
    let mut cursor = 0usize;
    while cursor < MAX_NAME {
        sb[base + cursor] = 0;
        cursor += 1;
    }
    cursor = 0usize;
    while cursor < name.len() && cursor < MAX_NAME {
        sb[base + cursor] = name[cursor];
        cursor += 1;
    }
    write_u32(sb, base + 16, size);
    write_u32(sb, base + 20, 1);
    write_u32(sb, base + 24, name.len() as u32);
}

fn clear_entry(index: usize) {
    let sb = superblock();
    write_u32(sb, entry_offset(index) + 20, 0);
}

fn encode_name(message: &mut rt::Message, name: &[u8]) {
    message.words[0] = name.len() as u32;
    let mut index = 0usize;
    while index < name.len() && index < MAX_NAME {
        message.words[1 + index / 4] |= (name[index] as u32) << ((index % 4) * 8);
        index += 1;
    }
}

fn message_name(message: &rt::Message, buffer: &mut [u8; MAX_NAME]) -> Option<usize> {
    let length = message.words[0] as usize;
    if length == 0 || length > MAX_NAME {
        return None;
    }
    let mut index = 0usize;
    while index < length {
        buffer[index] = ((message.words[1 + index / 4] >> ((index % 4) * 8)) & 0xff) as u8;
        index += 1;
    }
    Some(length)
}

fn block_io(block_request: u32, block_reply: u32, tag: u32, sector: u32) -> bool {
    let mut message = rt::Message::new(tag);
    message.words[0] = sector;
    message.len = 1;
    if rt::endpoint_send_blocking(block_request, &message).is_err() {
        return false;
    }
    match rt::endpoint_recv_blocking(block_reply) {
        Ok(reply) => reply.tag == rt::MSG_BLOCK_DONE && reply.words[0] == 0,
        Err(_) => false,
    }
}

fn write_superblock(block_request: u32, block_reply: u32) -> bool {
    let sb = superblock();
    let buffer = shared();
    let mut index = 0usize;
    while index < SUPERBLOCK_BYTES {
        buffer[index] = sb[index];
        index += 1;
    }
    block_io(block_request, block_reply, rt::MSG_BLOCK_WRITE, 0)
}

fn mount(block_request: u32, block_reply: u32) -> bool {
    if !block_io(block_request, block_reply, rt::MSG_BLOCK_READ, 0) {
        return false;
    }
    let buffer = shared();
    let sb = superblock();
    let mut index = 0usize;
    while index < SUPERBLOCK_BYTES {
        sb[index] = buffer[index];
        index += 1;
    }
    let mut valid = true;
    index = 0usize;
    while index < MAGIC.len() {
        if sb[index] != MAGIC[index] {
            valid = false;
        }
        index += 1;
    }
    if read_u32(sb, 8) != VERSION {
        valid = false;
    }
    if valid {
        return true;
    }
    index = 0usize;
    while index < SUPERBLOCK_BYTES {
        sb[index] = 0;
        index += 1;
    }
    index = 0usize;
    while index < MAGIC.len() {
        sb[index] = MAGIC[index];
        index += 1;
    }
    write_u32(sb, 8, VERSION);
    write_superblock(block_request, block_reply)
}

fn send_done(fs_reply: u32, status: u32) {
    let mut message = rt::Message::new(rt::MSG_FS_DONE);
    message.words[0] = status;
    message.len = 1;
    let _ = rt::endpoint_send_blocking(fs_reply, &message);
}

fn list_files(fs_reply: u32) {
    let sb = superblock();
    let mut index = 0usize;
    while index < ENTRIES {
        if entry_used(index) {
            let base = entry_offset(index);
            let length = read_u32(sb, base + 24) as usize;
            if length > 0 && length <= MAX_NAME {
                let mut message = rt::Message::new(rt::MSG_FS_NAME);
                encode_name(&mut message, &sb[base..base + length]);
                let _ = rt::endpoint_send_blocking(fs_reply, &message);
            }
        }
        index += 1;
    }
    send_done(fs_reply, 0);
}

fn read_file(fs_reply: u32, block_request: u32, block_reply: u32, name: &[u8]) {
    let (index, size) = match find_file(name) {
        Some(entry) => entry,
        None => {
            send_done(fs_reply, 1);
            return;
        }
    };
    if !block_io(
        block_request,
        block_reply,
        rt::MSG_BLOCK_READ,
        1 + index as u32,
    ) {
        send_done(fs_reply, 1);
        return;
    }
    let mut length = size as usize;
    if length > MAX_FILE {
        length = MAX_FILE;
    }
    let mut message = rt::Message::new(rt::MSG_FS_DATA);
    message.words[0] = length as u32;
    message.len = 1;
    let _ = rt::endpoint_send_blocking(fs_reply, &message);
    send_done(fs_reply, 0);
}

fn save_file(fs_reply: u32, block_request: u32, block_reply: u32, name: &[u8], length: usize) {
    if length > MAX_FILE {
        send_done(fs_reply, 1);
        return;
    }
    let index = match find_file(name) {
        Some((index, _)) => index,
        None => match free_entry() {
            Some(index) => index,
            None => {
                send_done(fs_reply, 1);
                return;
            }
        },
    };
    if !block_io(
        block_request,
        block_reply,
        rt::MSG_BLOCK_WRITE,
        1 + index as u32,
    ) {
        send_done(fs_reply, 1);
        return;
    }
    write_entry(index, name, length as u32);
    if !write_superblock(block_request, block_reply) {
        send_done(fs_reply, 1);
        return;
    }
    send_done(fs_reply, 0);
}

fn remove_file(fs_reply: u32, block_request: u32, block_reply: u32, name: &[u8]) {
    let index = match find_file(name) {
        Some((index, _)) => index,
        None => {
            send_done(fs_reply, 1);
            return;
        }
    };
    clear_entry(index);
    if !write_superblock(block_request, block_reply) {
        send_done(fs_reply, 1);
        return;
    }
    send_done(fs_reply, 0);
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_bytes(START);
    let block_request = rt::BOOTSTRAP_CAP0;
    let block_reply = rt::BOOTSTRAP_CAP1;
    let fs_request = rt::BOOTSTRAP_CAP2;
    let fs_reply = rt::BOOTSTRAP_CAP3;
    let shared_cap = match rt::shared_create(1) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let shared_va = match rt::shared_map(shared_cap) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    // SAFETY: single-threaded service; the shared mapping is installed once.
    unsafe {
        SHARED_VA = shared_va;
    }
    let rights = rt::RIGHTS_MAP | rt::RIGHTS_READ | rt::RIGHTS_WRITE | rt::RIGHTS_TRANSFER;
    let block_cap = match rt::cap_dup(shared_cap, rights) {
        Ok(handle) => handle,
        Err(_) => fail(),
    };
    let attach = rt::Message::new(rt::MSG_BLOCK_ATTACH);
    if rt::endpoint_send_cap_blocking(block_request, &attach, block_cap).is_err() {
        fail();
    }
    match rt::endpoint_recv_blocking(block_reply) {
        Ok(reply) if reply.tag == rt::MSG_BLOCK_ATTACHED => {}
        _ => fail(),
    }
    if !mount(block_request, block_reply) {
        fail();
    }
    let shell_cap = match rt::cap_dup(shared_cap, rights) {
        Ok(handle) => handle,
        Err(_) => {
            send_bytes(b"funos-fs: shell cap dup failed\n");
            fail()
        }
    };
    let attach_shell = rt::Message::new(rt::MSG_FS_ATTACH);
    if rt::endpoint_send_cap_blocking(fs_reply, &attach_shell, shell_cap).is_err() {
        send_bytes(b"funos-fs: shell cap send failed\n");
        fail()
    }
    send_bytes(MOUNTED);
    send_bytes(READY);
    loop {
        let message = match rt::endpoint_recv_blocking(fs_request) {
            Ok(message) => message,
            Err(_) => fail(),
        };
        if message.tag == rt::MSG_FS_LIST {
            list_files(fs_reply);
            continue;
        }
        let mut name = [0u8; MAX_NAME];
        let length = match message_name(&message, &mut name) {
            Some(length) => length,
            None => {
                send_done(fs_reply, 1);
                continue;
            }
        };
        let name = &name[..length];
        match message.tag {
            rt::MSG_FS_READ => read_file(fs_reply, block_request, block_reply, name),
            rt::MSG_FS_SAVE => {
                let data_length = message.words[5] as usize;
                save_file(fs_reply, block_request, block_reply, name, data_length);
            }
            rt::MSG_FS_REMOVE => remove_file(fs_reply, block_request, block_reply, name),
            _ => send_done(fs_reply, 1),
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
