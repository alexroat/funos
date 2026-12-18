//! M4 POSIX personality/VFS bring-up service.
//!
//! The shell loader spawns this service with:
//!   cap0 = FS request endpoint
//!   cap1 = FS reply endpoint
//!   cap2 = POSIX request endpoint (shared with the current child)
//!   cap3 = POSIX reply endpoint (shared with the current child)
//!
//! It then transfers the FS shared page over cap2 as a setup message. The
//! service owns the application fd table and mediates all file operations for
//! the one active child process (the shell serializes `run`). Paths are
//! resolved from the root; per-process cwd and fork/exec come later.

#![no_std]
#![no_main]

use funos_runtime as rt;

static START: &[u8] = b"funos-posix: start\n";
static READY: &[u8] = b"funos-posix: ready\n";
static FAILED: &[u8] = b"funos-posix: failed\n";

const FS_PATH_OFFSET: usize = 2048;
const MAX_APP_FDS: usize = 16;
const FIRST_APP_FD: u32 = 3;
const MAX_APP_PATH: usize = 48;
const MAX_APP_WRITE: usize = 48;
const MAX_APP_READ: usize = 52;

#[derive(Clone, Copy)]
struct AppFd {
    used: bool,
    service_fd: u32,
}

static mut APP_FDS: [AppFd; MAX_APP_FDS] = [AppFd {
    used: false,
    service_fd: 0,
}; MAX_APP_FDS];
static mut SHARED_VA: u64 = 0;

fn fail() -> ! {
    let _ = rt::write(FAILED);
    rt::exit(1)
}

fn shared() -> &'static mut [u8; 4096] {
    unsafe { &mut *(SHARED_VA as *mut [u8; 4096]) }
}

fn send(reply: u32, message: &rt::Message) {
    let _ = rt::endpoint_send_blocking(reply, message);
}

fn send_done(reply: u32, status: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_DONE);
    message.words[0] = status;
    message.len = 1;
    send(reply, &message);
}

fn send_fd(reply: u32, fd: Option<u32>) {
    let mut message = rt::Message::new(rt::MSG_POSIX_FD);
    match fd {
        Some(fd) => {
            message.words[0] = 0;
            message.words[1] = fd;
        }
        None => {
            message.words[0] = 1;
            message.words[1] = 0;
        }
    }
    message.len = 2;
    send(reply, &message);
}

fn send_data(reply: u32, buffer: &[u8]) {
    let mut message = rt::Message::new(rt::MSG_POSIX_DATA);
    message.words[0] = buffer.len() as u32;
    let mut index = 0usize;
    while index < buffer.len() && index < MAX_APP_READ {
        message.words[1 + index / 4] |= (buffer[index] as u32) << ((index % 4) * 8);
        index += 1;
    }
    message.len = 1 + ((buffer.len() as u32 + 3) / 4);
    send(reply, &message);
}

fn message_bytes(message: &rt::Message, word_offset: usize, length: usize, out: &mut [u8]) -> bool {
    if length > out.len() {
        return false;
    }
    let mut index = 0usize;
    while index < length {
        let word = word_offset + index / 4;
        if word >= message.words.len() {
            return false;
        }
        out[index] = ((message.words[word] >> ((index % 4) * 8)) & 0xff) as u8;
        index += 1;
    }
    true
}

fn fs_request(reply_endpoint: u32, message: &rt::Message) -> Option<rt::Message> {
    if rt::endpoint_send_blocking(rt::BOOTSTRAP_CAP0, message).is_err() {
        return None;
    }
    let reply = match rt::endpoint_recv_blocking(rt::BOOTSTRAP_CAP1) {
        Ok(reply) => reply,
        Err(_) => return None,
    };
    let _ = reply_endpoint;
    Some(reply)
}

fn fs_open(path: &[u8], flags: u32) -> Option<u32> {
    if path.is_empty() || path.len() > 255 {
        return None;
    }
    let sh = shared();
    let mut offset = 0usize;
    if path[0] != b'/' {
        sh[FS_PATH_OFFSET] = b'/';
        offset = 1;
    }
    if offset + path.len() > 255 {
        return None;
    }
    let mut index = 0usize;
    while index < path.len() {
        sh[FS_PATH_OFFSET + offset + index] = path[index];
        index += 1;
    }
    let mut message = rt::Message::new(rt::MSG_FS_OPEN);
    message.words[0] = (offset + path.len()) as u32;
    message.words[1] = flags;
    message.len = 2;
    let reply = fs_request(0, &message)?;
    if reply.tag != rt::MSG_FS_FD || reply.words[0] != 0 {
        return None;
    }
    Some(reply.words[1])
}

fn fs_close(service_fd: u32) -> bool {
    let mut message = rt::Message::new(rt::MSG_FS_CLOSE);
    message.words[0] = service_fd;
    message.len = 1;
    match fs_request(0, &message) {
        Some(reply) => reply.tag == rt::MSG_FS_DONE && reply.words[0] == 0,
        None => false,
    }
}

fn fs_read(service_fd: u32, maximum: usize, out: &mut [u8; MAX_APP_READ]) -> Option<usize> {
    let mut message = rt::Message::new(rt::MSG_FS_READ_FD);
    message.words[0] = service_fd;
    message.words[1] = maximum as u32;
    message.len = 2;
    if rt::endpoint_send_blocking(rt::BOOTSTRAP_CAP0, &message).is_err() {
        return None;
    }
    let mut data_length = 0usize;
    let mut received = false;
    loop {
        let reply = match rt::endpoint_recv_blocking(rt::BOOTSTRAP_CAP1) {
            Ok(reply) => reply,
            Err(_) => return None,
        };
        if reply.tag == rt::MSG_FS_DATA {
            data_length = reply.words[0] as usize;
            if data_length > maximum || data_length > MAX_APP_READ {
                return None;
            }
            let sh = shared();
            let mut index = 0usize;
            while index < data_length {
                out[index] = sh[index];
                index += 1;
            }
            received = true;
        } else if reply.tag == rt::MSG_FS_DONE {
            if reply.words[0] != 0 {
                return None;
            }
            if !received {
                return Some(0);
            }
            return Some(data_length);
        } else {
            return None;
        }
    }
}

fn fs_write(service_fd: u32, length: usize) -> bool {
    let mut message = rt::Message::new(rt::MSG_FS_WRITE_FD);
    message.words[0] = service_fd;
    message.words[1] = length as u32;
    message.len = 2;
    match fs_request(0, &message) {
        Some(reply) => reply.tag == rt::MSG_FS_DONE && reply.words[0] == 0,
        None => false,
    }
}

fn allocate_app_fd(service_fd: u32) -> Option<u32> {
    let mut index = 0usize;
    while index < MAX_APP_FDS {
        if !unsafe { APP_FDS[index].used } {
            unsafe {
                APP_FDS[index].used = true;
                APP_FDS[index].service_fd = service_fd;
            }
            return Some(FIRST_APP_FD + index as u32);
        }
        index += 1;
    }
    None
}

fn app_service_fd(app_fd: u32) -> Option<u32> {
    if app_fd < FIRST_APP_FD || app_fd >= FIRST_APP_FD + MAX_APP_FDS as u32 {
        return None;
    }
    let index = (app_fd - FIRST_APP_FD) as usize;
    unsafe {
        if APP_FDS[index].used {
            Some(APP_FDS[index].service_fd)
        } else {
            None
        }
    }
}

fn close_app_fd(app_fd: u32) -> bool {
    let index = if app_fd < FIRST_APP_FD || app_fd >= FIRST_APP_FD + MAX_APP_FDS as u32 {
        return false;
    } else {
        (app_fd - FIRST_APP_FD) as usize
    };
    let service_fd = unsafe {
        if !APP_FDS[index].used {
            return false;
        }
        APP_FDS[index].service_fd
    };
    let closed = fs_close(service_fd);
    unsafe {
        APP_FDS[index].used = false;
    }
    closed
}

fn close_all() {
    let mut index = 0usize;
    while index < MAX_APP_FDS {
        let used = unsafe { APP_FDS[index].used };
        if used {
            let service_fd = unsafe { APP_FDS[index].service_fd };
            let _ = fs_close(service_fd);
            unsafe {
                APP_FDS[index].used = false;
            }
        }
        index += 1;
    }
}

fn handle_open(reply_endpoint: u32, message: &rt::Message) {
    let length = message.words[0] as usize;
    let flags = message.words[1];
    if length == 0 || length > MAX_APP_PATH {
        send_fd(reply_endpoint, None);
        return;
    }
    let mut path = [0u8; MAX_APP_PATH];
    if !message_bytes(message, 2, length, &mut path) {
        send_fd(reply_endpoint, None);
        return;
    }
    let service_fd = match fs_open(&path[..length], flags) {
        Some(fd) => fd,
        None => {
            send_fd(reply_endpoint, None);
            return;
        }
    };
    match allocate_app_fd(service_fd) {
        Some(fd) => send_fd(reply_endpoint, Some(fd)),
        None => {
            let _ = fs_close(service_fd);
            send_fd(reply_endpoint, None);
        }
    }
}

fn handle_read(reply_endpoint: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let maximum = message.words[1] as usize;
    if maximum == 0 {
        send_data(reply_endpoint, &[]);
        return;
    }
    let service_fd = match app_service_fd(app_fd) {
        Some(fd) => fd,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    let limit = if maximum > MAX_APP_READ {
        MAX_APP_READ
    } else {
        maximum
    };
    let mut buffer = [0u8; MAX_APP_READ];
    match fs_read(service_fd, limit, &mut buffer) {
        Some(length) => send_data(reply_endpoint, &buffer[..length]),
        None => send_done(reply_endpoint, 1),
    }
}

fn handle_write(reply_endpoint: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let length = message.words[1] as usize;
    if length > MAX_APP_WRITE {
        send_done(reply_endpoint, 1);
        return;
    }
    let service_fd = match app_service_fd(app_fd) {
        Some(fd) => fd,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    let mut buffer = [0u8; MAX_APP_WRITE];
    if !message_bytes(message, 2, length, &mut buffer) {
        send_done(reply_endpoint, 1);
        return;
    }
    let sh = shared();
    let mut index = 0usize;
    while index < length {
        sh[index] = buffer[index];
        index += 1;
    }
    send_done(
        reply_endpoint,
        if fs_write(service_fd, length) { 0 } else { 1 },
    );
}

fn handle_message(reply_endpoint: u32, message: &rt::Message) {
    match message.tag {
        rt::MSG_POSIX_BEGIN | rt::MSG_POSIX_END => close_all(),
        rt::MSG_POSIX_OPEN => handle_open(reply_endpoint, message),
        rt::MSG_POSIX_READ => handle_read(reply_endpoint, message),
        rt::MSG_POSIX_WRITE => handle_write(reply_endpoint, message),
        rt::MSG_POSIX_CLOSE => {
            let closed = close_app_fd(message.words[0]);
            send_done(reply_endpoint, if closed { 0 } else { 1 });
        }
        _ => {}
    }
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let _ = rt::write(START);
    let setup = match rt::endpoint_recv_cap_blocking(rt::BOOTSTRAP_CAP2) {
        Ok(received) if received.message.tag == rt::MSG_POSIX_SETUP => received,
        _ => fail(),
    };
    let address = match rt::shared_map(setup.capability) {
        Ok(address) => address,
        Err(_) => fail(),
    };
    unsafe {
        SHARED_VA = address;
    }
    let mut ready = rt::Message::new(rt::MSG_POSIX_READY);
    ready.len = 0;
    if rt::endpoint_send_blocking(rt::BOOTSTRAP_CAP3, &ready).is_err() {
        fail();
    }
    let _ = rt::write(READY);
    loop {
        let message = match rt::endpoint_recv_blocking(rt::BOOTSTRAP_CAP2) {
            Ok(message) => message,
            Err(_) => fail(),
        };
        handle_message(rt::BOOTSTRAP_CAP3, &message);
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
