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

use capax_runtime as rt;

static START: &[u8] = b"capax-posix: start\n";
static READY: &[u8] = b"capax-posix: ready\n";
static FAILED: &[u8] = b"capax-posix: failed\n";

const FS_PATH_OFFSET: usize = 2048;
const MAX_APP_FDS: usize = 16;
const FIRST_APP_FD: u32 = 3;
const MAX_APP_PATH: usize = 255;
const MAX_INLINE_PATH: usize = 48;
const MAX_INLINE_NAME: usize = 52;
const MAX_LONG_NAME: usize = 255;
const NAME_CHUNK: usize = 44;
const MAX_APP_WRITE: usize = 40;
const MAX_SOCKET_SENDTO: usize = 32;
const MAX_SOCKET_RECVFROM: usize = 44;
const MAX_APP_READ: usize = 52;
const MAX_CWD: usize = 255;
const MAX_CLIENTS: usize = 16;
const MAX_PROCESSES: usize = 16;
const MAX_SIGNALS: usize = 32;
const MAX_FS_FDS: usize = 32;
const MAX_PIPES: usize = 8;
const PIPE_BUFFER: usize = 512;

#[derive(Clone, Copy)]
struct AppFd {
    used: bool,
    service_fd: u32,
    socket: bool,
    pipe: u8,
    special: u8,
}

#[derive(Clone, Copy)]
struct Client {
    used: bool,
    pid: u32,
    ppid: u32,
    fds: [AppFd; MAX_APP_FDS],
    cwd: [u8; MAX_CWD],
    cwd_len: usize,
    staged_path: [u8; MAX_APP_PATH],
    staged_len: usize,
    staged_total: usize,
    rename_paths: [[u8; MAX_APP_PATH]; 2],
    rename_len: [usize; 2],
    rename_total: [usize; 2],
    reply: u32,
    stdio_fd: [u32; 3],
}

const EMPTY_FD: AppFd = AppFd {
    used: false,
    service_fd: 0,
    socket: false,
    pipe: 0,
    special: 0,
};
#[derive(Clone, Copy)]
struct Pipe {
    used: bool,
    readers: u32,
    writers: u32,
    head: u32,
    length: u32,
    buffer: [u8; PIPE_BUFFER],
    pending_read_reply: u32,
    pending_read_max: u32,
    pending_write_reply: u32,
    pending_write_len: u32,
    pending_write_pid: u32,
    pending_write_data: [u8; MAX_APP_WRITE],
}

const EMPTY_PIPE: Pipe = Pipe {
    used: false,
    readers: 0,
    writers: 0,
    head: 0,
    length: 0,
    buffer: [0; PIPE_BUFFER],
    pending_read_reply: 0,
    pending_read_max: 0,
    pending_write_reply: 0,
    pending_write_len: 0,
    pending_write_pid: 0,
    pending_write_data: [0; MAX_APP_WRITE],
};

const EMPTY_CLIENT: Client = Client {
    used: false,
    pid: 0,
    ppid: 0,
    fds: [EMPTY_FD; MAX_APP_FDS],
    cwd: [0; MAX_CWD],
    cwd_len: 1,
    staged_path: [0; MAX_APP_PATH],
    staged_len: 0,
    staged_total: 0,
    rename_paths: [[0; MAX_APP_PATH]; 2],
    rename_len: [0; 2],
    rename_total: [0; 2],
    reply: 0,
    stdio_fd: [0; 3],
};

#[derive(Clone, Copy)]
struct SignalAction {
    handler: u64,
    flags: u32,
    mask: u32,
}

const EMPTY_SIGNAL_ACTION: SignalAction = SignalAction {
    handler: 0,
    flags: 0,
    mask: 0,
};

fn default_signal_action(signal: u32) -> u32 {
    // 0 = ignore, 1 = terminate, 2 = stop (stop is not implemented yet).
    match signal {
        17 | 18 => 0,           // SIGCHLD, SIGCONT
        19 | 20 | 21 | 22 => 2, // SIGSTOP, SIGTSTP, SIGTTIN, SIGTTOU
        _ => 1,
    }
}

#[derive(Clone, Copy)]
struct Proc {
    used: bool,
    native_pid: u32,
    posix_pid: u32,
    ppid_native: u32,
    ppid_posix: u32,
    handle: u32,
    exited: bool,
    exit_code: u32,
    waiting: bool,
    wait_target: i32,
    self_handle: u32,
    mask: u32,
    actions: [SignalAction; MAX_SIGNALS],
}

const EMPTY_PROC: Proc = Proc {
    used: false,
    native_pid: 0,
    posix_pid: 0,
    ppid_native: 0,
    ppid_posix: 0,
    handle: 0,
    exited: false,
    exit_code: 0,
    waiting: false,
    wait_target: 0,
    self_handle: 0,
    mask: 0,
    actions: [EMPTY_SIGNAL_ACTION; MAX_SIGNALS],
};

static mut APP_FDS: [AppFd; MAX_APP_FDS] = [AppFd {
    used: false,
    service_fd: 0,
    socket: false,
    pipe: 0,
    special: 0,
}; MAX_APP_FDS];
static mut CLIENTS: [Client; MAX_CLIENTS] = [EMPTY_CLIENT; MAX_CLIENTS];
static mut PROCS: [Proc; MAX_PROCESSES] = [EMPTY_PROC; MAX_PROCESSES];
static mut PIPES: [Pipe; MAX_PIPES] = [EMPTY_PIPE; MAX_PIPES];
static mut NEXT_POSIX_PID: u32 = 1;
static mut FS_REFS: [u8; MAX_FS_FDS] = [0; MAX_FS_FDS];
static mut SHARED_VA: u64 = 0;
static mut NET_REQUEST: u32 = 0;
static mut NET_REPLY: u32 = 0;
static mut CONSOLE_OUT: u32 = 0;
static mut CONSOLE_IN: u32 = 0;
static mut CWD: [u8; MAX_CWD] = [0; MAX_CWD];
static mut CWD_LEN: usize = 1;
static mut STAGED_PATH: [u8; MAX_APP_PATH] = [0; MAX_APP_PATH];
static mut STAGED_LEN: usize = 0;
static mut STAGED_TOTAL: usize = 0;
static mut RENAME_PATH: [[u8; MAX_APP_PATH]; 2] = [[0; MAX_APP_PATH]; 2];
static mut RENAME_LEN: [usize; 2] = [0; 2];
static mut RENAME_TOTAL: [usize; 2] = [0; 2];
static mut STDIO_FD: [u32; 3] = [0; 3];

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

fn send_fd_from(reply: u32, fd: Option<u32>, address: u32, port: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_FD);
    match fd {
        Some(fd) => {
            message.words[0] = 0;
            message.words[1] = fd;
            message.words[2] = address;
            message.words[3] = port;
        }
        None => {
            message.words[0] = 1;
        }
    }
    message.len = 4;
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

fn send_data_from(reply: u32, buffer: &[u8], address: u32, port: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_DATA_FROM);
    message.words[0] = buffer.len() as u32;
    let mut index = 0usize;
    while index < buffer.len() && index < MAX_SOCKET_RECVFROM {
        message.words[1 + index / 4] |= (buffer[index] as u32) << ((index % 4) * 8);
        index += 1;
    }
    message.words[12] = address;
    message.words[13] = port;
    message.len = 14;
    send(reply, &message);
}

fn send_name(reply_endpoint: u32, name: &[u8]) {
    if name.len() <= MAX_INLINE_NAME {
        let mut message = rt::Message::new(rt::MSG_POSIX_NAME);
        message.words[0] = name.len() as u32;
        let mut index = 0usize;
        while index < name.len() {
            message.words[1 + index / 4] |= (name[index] as u32) << ((index % 4) * 8);
            index += 1;
        }
        message.len = 1 + ((name.len() as u32 + 3) / 4);
        send(reply_endpoint, &message);
        return;
    }
    let mut offset = 0usize;
    while offset < name.len() {
        let mut chunk = name.len() - offset;
        if chunk > NAME_CHUNK {
            chunk = NAME_CHUNK;
        }
        let mut message = rt::Message::new(rt::MSG_POSIX_NAME_PART);
        message.words[0] = name.len() as u32;
        message.words[1] = offset as u32;
        message.words[2] = chunk as u32;
        let mut index = 0usize;
        while index < chunk {
            message.words[3 + index / 4] |= (name[offset + index] as u32) << ((index % 4) * 8);
            index += 1;
        }
        message.len = 3 + ((chunk as u32 + 3) / 4);
        send(reply_endpoint, &message);
        offset += chunk;
    }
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

fn copy_shared_path(path: &[u8]) -> bool {
    if path.is_empty() || path.len() > 255 {
        return false;
    }
    let sh = shared();
    let mut index = 0usize;
    while index < path.len() {
        sh[FS_PATH_OFFSET + index] = path[index];
        index += 1;
    }
    true
}

fn fs_path_done(tag: u32, path: &[u8]) -> bool {
    if !copy_shared_path(path) {
        return false;
    }
    let mut message = rt::Message::new(tag);
    message.words[0] = path.len() as u32;
    message.len = 1;
    match fs_request(0, &message) {
        Some(reply) => reply.tag == rt::MSG_FS_DONE && reply.words[0] == 0,
        None => false,
    }
}

fn fs_stats(path: &[u8]) -> Option<(u32, u32)> {
    if !copy_shared_path(path) {
        return None;
    }
    let mut message = rt::Message::new(rt::MSG_FS_STAT_PATH);
    message.words[0] = path.len() as u32;
    message.len = 1;
    let reply = fs_request(0, &message)?;
    if reply.tag != rt::MSG_FS_STAT || reply.words[0] != 0 {
        return None;
    }
    Some((reply.words[1], reply.words[2]))
}

fn fs_stat_fd(service_fd: u32) -> Option<(u32, u32)> {
    let mut message = rt::Message::new(rt::MSG_FS_STAT_FD);
    message.words[0] = service_fd;
    message.len = 1;
    let reply = fs_request(0, &message)?;
    if reply.tag != rt::MSG_FS_STAT || reply.words[0] != 0 {
        return None;
    }
    Some((reply.words[1], reply.words[2]))
}

fn fs_lseek(service_fd: u32, offset: i32, whence: u32) -> Option<u32> {
    let mut message = rt::Message::new(rt::MSG_FS_SEEK);
    message.words[0] = service_fd;
    message.words[1] = offset as u32;
    message.words[2] = whence;
    message.len = 3;
    let reply = fs_request(0, &message)?;
    if reply.tag != rt::MSG_FS_DONE || reply.words[0] != 0 {
        return None;
    }
    Some(reply.words[1])
}

fn normalize_absolute(input: &[u8], out: &mut [u8; 256]) -> Option<usize> {
    let mut starts = [0usize; 32];
    let mut lengths = [0usize; 32];
    let mut depth = 0usize;
    let mut index = 0usize;
    while index < input.len() {
        while index < input.len() && input[index] == b'/' {
            index += 1;
        }
        if index >= input.len() {
            break;
        }
        let start = index;
        while index < input.len() && input[index] != b'/' {
            index += 1;
        }
        let component = &input[start..index];
        if component == b"." {
            continue;
        }
        if component == b".." {
            if depth > 0 {
                depth -= 1;
            }
            continue;
        }
        if depth >= starts.len() {
            return None;
        }
        starts[depth] = start;
        lengths[depth] = component.len();
        depth += 1;
    }
    if depth == 0 {
        out[0] = b'/';
        return Some(1);
    }
    let mut length = 0usize;
    let mut slot = 0usize;
    while slot < depth {
        if length + 1 + lengths[slot] > 255 {
            return None;
        }
        out[length] = b'/';
        length += 1;
        let mut byte = 0usize;
        while byte < lengths[slot] {
            out[length] = input[starts[slot] + byte];
            length += 1;
            byte += 1;
        }
        slot += 1;
    }
    Some(length)
}

fn app_absolute(path: &[u8], out: &mut [u8; 256]) -> Option<usize> {
    if path.is_empty() {
        return None;
    }
    let mut combined = [0u8; 256];
    let mut length = 0usize;
    if path[0] == b'/' {
        while length < path.len() {
            combined[length] = path[length];
            length += 1;
        }
    } else {
        unsafe {
            while length < CWD_LEN {
                combined[length] = CWD[length];
                length += 1;
            }
        }
        if length == 0 || combined[length - 1] != b'/' {
            if length >= combined.len() {
                return None;
            }
            combined[length] = b'/';
            length += 1;
        }
        let mut index = 0usize;
        while index < path.len() {
            if length >= combined.len() {
                return None;
            }
            combined[length] = path[index];
            length += 1;
            index += 1;
        }
    }
    normalize_absolute(&combined[..length], out)
}

fn fs_open(path: &[u8], flags: u32) -> Option<u32> {
    if !copy_shared_path(path) {
        return None;
    }
    let mut message = rt::Message::new(rt::MSG_FS_OPEN);
    message.words[0] = path.len() as u32;
    message.words[1] = flags;
    message.len = 2;
    let reply = fs_request(0, &message)?;
    if reply.tag != rt::MSG_FS_FD || reply.words[0] != 0 {
        return None;
    }
    Some(reply.words[1])
}

fn fs_mkdir(path: &[u8]) -> bool {
    fs_path_done(rt::MSG_FS_MKDIR, path)
}

fn fs_remove(path: &[u8]) -> bool {
    fs_path_done(rt::MSG_FS_REMOVE_PATH, path)
}

fn fs_rename(old_path: &[u8], new_path: &[u8]) -> bool {
    if old_path.is_empty()
        || new_path.is_empty()
        || old_path.len() > 255
        || new_path.len() > 255
    {
        return false;
    }
    let sh = shared();
    let mut index = 0usize;
    while index < old_path.len() {
        sh[rt::FS_PATH_OFFSET + index] = old_path[index];
        index += 1;
    }
    index = 0;
    while index < new_path.len() {
        sh[rt::FS_PATH2_OFFSET + index] = new_path[index];
        index += 1;
    }
    let mut message = rt::Message::new(rt::MSG_FS_RENAME);
    message.words[0] = old_path.len() as u32;
    message.words[1] = new_path.len() as u32;
    message.len = 2;
    match fs_request(0, &message) {
        Some(reply) => reply.tag == rt::MSG_FS_DONE && reply.words[0] == 0,
        None => false,
    }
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

fn ref_service_fd(service_fd: u32) {
    let index = service_fd as usize;
    if index < MAX_FS_FDS {
        unsafe {
            FS_REFS[index] = FS_REFS[index].saturating_add(1);
        }
    }
}

fn release_service_fd(service_fd: u32) -> bool {
    let index = service_fd as usize;
    if index >= MAX_FS_FDS {
        return false;
    }
    unsafe {
        if FS_REFS[index] > 1 {
            FS_REFS[index] -= 1;
            true
        } else {
            FS_REFS[index] = 0;
            fs_close(service_fd)
        }
    }
}

fn allocate_app_fd(service_fd: u32) -> Option<u32> {
    let mut index = 0usize;
    while index < MAX_APP_FDS {
        if !unsafe { APP_FDS[index].used } {
            unsafe {
                APP_FDS[index].used = true;
                APP_FDS[index].service_fd = service_fd;
                APP_FDS[index].socket = false;
                APP_FDS[index].pipe = 0;
                APP_FDS[index].special = 0;
            }
            ref_service_fd(service_fd);
            return Some(FIRST_APP_FD + index as u32);
        }
        index += 1;
    }
    None
}

fn allocate_socket_fd(net_id: u32) -> Option<u32> {
    let mut index = 0usize;
    while index < MAX_APP_FDS {
        if !unsafe { APP_FDS[index].used } {
            unsafe {
                APP_FDS[index].used = true;
                APP_FDS[index].service_fd = net_id;
                APP_FDS[index].socket = true;
                APP_FDS[index].pipe = 0;
                APP_FDS[index].special = 0;
            }
            return Some(FIRST_APP_FD + index as u32);
        }
        index += 1;
    }
    None
}

fn app_socket_fd(app_fd: u32) -> Option<u32> {
    if app_fd < FIRST_APP_FD || app_fd >= FIRST_APP_FD + MAX_APP_FDS as u32 {
        return None;
    }
    let index = (app_fd - FIRST_APP_FD) as usize;
    unsafe {
        if APP_FDS[index].used && APP_FDS[index].socket {
            Some(APP_FDS[index].service_fd)
        } else {
            None
        }
    }
}

fn allocate_pipe_fd(pipe_id: u32, read: bool) -> Option<u32> {
    let mut index = 0usize;
    while index < MAX_APP_FDS {
        if !unsafe { APP_FDS[index].used } {
            unsafe {
                APP_FDS[index].used = true;
                APP_FDS[index].service_fd = pipe_id;
                APP_FDS[index].socket = false;
                APP_FDS[index].pipe = if read { 1 } else { 2 };
                APP_FDS[index].special = 0;
            }
            return Some(FIRST_APP_FD + index as u32);
        }
        index += 1;
    }
    None
}

fn app_pipe_fd(app_fd: u32) -> Option<(u32, bool)> {
    if app_fd < FIRST_APP_FD || app_fd >= FIRST_APP_FD + MAX_APP_FDS as u32 {
        return None;
    }
    let index = (app_fd - FIRST_APP_FD) as usize;
    unsafe {
        if APP_FDS[index].used && APP_FDS[index].pipe != 0 {
            Some((APP_FDS[index].service_fd, APP_FDS[index].pipe == 1))
        } else {
            None
        }
    }
}

fn allocate_special_fd(kind: u8) -> Option<u32> {
    let mut index = 0usize;
    while index < MAX_APP_FDS {
        if !unsafe { APP_FDS[index].used } {
            unsafe {
                APP_FDS[index].used = true;
                APP_FDS[index].service_fd = 0;
                APP_FDS[index].socket = false;
                APP_FDS[index].pipe = 0;
                APP_FDS[index].special = kind;
            }
            return Some(FIRST_APP_FD + index as u32);
        }
        index += 1;
    }
    None
}

fn app_special_fd(app_fd: u32) -> Option<u8> {
    if app_fd < FIRST_APP_FD || app_fd >= FIRST_APP_FD + MAX_APP_FDS as u32 {
        return None;
    }
    let index = (app_fd - FIRST_APP_FD) as usize;
    unsafe {
        if APP_FDS[index].used && APP_FDS[index].special != 0 {
            Some(APP_FDS[index].special)
        } else {
            None
        }
    }
}

fn release_fd_entry(fd: AppFd) {
    if fd.special != 0 {
        return;
    }
    if fd.pipe != 0 {
        pipe_close_ref(fd.service_fd, fd.pipe == 1);
    } else if fd.socket {
        let _ = net_close(fd.service_fd);
    } else {
        let _ = release_service_fd(fd.service_fd);
    }
}

fn ref_app_fd(entry: AppFd) {
    if entry.special != 0 {
        return;
    }
    if entry.pipe != 0 {
        pipe_clone_ref(entry.service_fd, entry.pipe == 1);
    } else {
        ref_service_fd(entry.service_fd);
    }
}

fn dup_source(old_fd: u32) -> Option<AppFd> {
    let target = if old_fd < 3 {
        unsafe { STDIO_FD[old_fd as usize] }
    } else {
        old_fd
    };
    if target < FIRST_APP_FD || target >= FIRST_APP_FD + MAX_APP_FDS as u32 {
        if old_fd < 3 && target == 0 {
            // Default stdio is implicit: there is no app fd table entry. Synthesize
            // the equivalent console special fd so dup/dup2 can save and restore it.
            return Some(AppFd {
                used: true,
                service_fd: 0,
                socket: false,
                pipe: 0,
                special: 3,
            });
        }
        return None;
    }
    let index = (target - FIRST_APP_FD) as usize;
    unsafe {
        if !APP_FDS[index].used || APP_FDS[index].socket {
            return None;
        }
        Some(APP_FDS[index])
    }
}

fn allocate_dup(entry: AppFd) -> Option<u32> {
    let mut index = 0usize;
    while index < MAX_APP_FDS {
        if !unsafe { APP_FDS[index].used } {
            unsafe {
                APP_FDS[index] = entry;
            }
            ref_app_fd(entry);
            return Some(FIRST_APP_FD + index as u32);
        }
        index += 1;
    }
    None
}

fn handle_dup(reply: u32, message: &rt::Message) {
    let old_fd = message.words[0];
    match dup_source(old_fd).and_then(allocate_dup) {
        Some(fd) => send_fd(reply, Some(fd)),
        None => send_fd(reply, None),
    }
}

fn pipe_alloc() -> Option<u32> {
    let mut index = 0usize;
    while index < MAX_PIPES {
        if !unsafe { PIPES[index].used } {
            unsafe {
                PIPES[index] = Pipe {
                    used: true,
                    readers: 1,
                    writers: 1,
                    head: 0,
                    length: 0,
                    buffer: [0; PIPE_BUFFER],
                    pending_read_reply: 0,
                    pending_read_max: 0,
                    pending_write_reply: 0,
                    pending_write_len: 0,
                    pending_write_pid: 0,
                    pending_write_data: [0; MAX_APP_WRITE],
                };
            }
            return Some(index as u32);
        }
        index += 1;
    }
    None
}

fn pipe_clone_ref(pipe_id: u32, read: bool) {
    let index = pipe_id as usize;
    if index >= MAX_PIPES {
        return;
    }
    unsafe {
        if read {
            PIPES[index].readers = PIPES[index].readers.saturating_add(1);
        } else {
            PIPES[index].writers = PIPES[index].writers.saturating_add(1);
        }
    }
}

fn pipe_complete_pending_write(index: usize) {
    let reply = unsafe { PIPES[index].pending_write_reply };
    if reply == 0 {
        return;
    }
    let readers = unsafe { PIPES[index].readers };
    if readers == 0 {
        unsafe {
            PIPES[index].pending_write_reply = 0;
            PIPES[index].pending_write_len = 0;
            PIPES[index].pending_write_pid = 0;
        }
        send_done(reply, 1);
        return;
    }
    let length = unsafe { PIPES[index].pending_write_len } as usize;
    let current = unsafe { PIPES[index].length } as usize;
    if current + length > PIPE_BUFFER {
        return;
    }
    let mut data = [0u8; MAX_APP_WRITE];
    unsafe {
        let mut i = 0usize;
        while i < length {
            data[i] = PIPES[index].pending_write_data[i];
            i += 1;
        }
    }
    unsafe {
        let head = PIPES[index].head as usize;
        let mut i = 0usize;
        while i < length {
            PIPES[index].buffer[(head + current + i) % PIPE_BUFFER] = data[i];
            i += 1;
        }
        PIPES[index].length = (current + length) as u32;
        PIPES[index].pending_write_reply = 0;
        PIPES[index].pending_write_len = 0;
        PIPES[index].pending_write_pid = 0;
    }
    send_done(reply, 0);
    pipe_complete_pending_read(index);
}

fn pipe_complete_pending_read(index: usize) {
    let reply = unsafe { PIPES[index].pending_read_reply };
    if reply == 0 {
        return;
    }
    let length = unsafe { PIPES[index].length } as usize;
    let writers = unsafe { PIPES[index].writers };
    if length == 0 && writers != 0 {
        return;
    }
    let maximum = unsafe { PIPES[index].pending_read_max } as usize;
    let take = if length < maximum { length } else { maximum };
    let mut data = [0u8; MAX_APP_READ];
    if take > 0 {
        unsafe {
            let head = PIPES[index].head as usize;
            let mut i = 0usize;
            while i < take {
                data[i] = PIPES[index].buffer[(head + i) % PIPE_BUFFER];
                i += 1;
            }
            PIPES[index].head = ((head + take) % PIPE_BUFFER) as u32;
            PIPES[index].length = (length - take) as u32;
        }
    }
    unsafe {
        PIPES[index].pending_read_reply = 0;
        PIPES[index].pending_read_max = 0;
    }
    if take > 0 {
        send_data(reply, &data[..take]);
    } else {
        send_data(reply, &[]);
    }
    pipe_complete_pending_write(index);
}

fn pipe_read(pipe_id: u32, maximum: usize, reply: u32) {
    let index = pipe_id as usize;
    if index >= MAX_PIPES || !unsafe { PIPES[index].used } {
        send_done(reply, 1);
        return;
    }
    if unsafe { PIPES[index].pending_read_reply != 0 } {
        send_done(reply, 1);
        return;
    }
    let limit = if maximum > MAX_APP_READ {
        MAX_APP_READ
    } else {
        maximum
    };
    let length = unsafe { PIPES[index].length } as usize;
    let writers = unsafe { PIPES[index].writers };
    if length > 0 {
        let take = if length < limit { length } else { limit };
        let mut data = [0u8; MAX_APP_READ];
        unsafe {
            let head = PIPES[index].head as usize;
            let mut i = 0usize;
            while i < take {
                data[i] = PIPES[index].buffer[(head + i) % PIPE_BUFFER];
                i += 1;
            }
            PIPES[index].head = ((head + take) % PIPE_BUFFER) as u32;
            PIPES[index].length = (length - take) as u32;
        }
        send_data(reply, &data[..take]);
        pipe_complete_pending_write(index);
        return;
    }
    if writers == 0 {
        send_data(reply, &[]);
        return;
    }
    unsafe {
        PIPES[index].pending_read_reply = reply;
        PIPES[index].pending_read_max = limit as u32;
    }
}

fn signal_native_process(native_pid: u32, signal: u32) {
    if signal == 0 || signal >= MAX_SIGNALS as u32 {
        return;
    }
    if let Some(index) = proc_by_native(native_pid) {
        let (self_handle, child_handle) =
            unsafe { (PROCS[index].self_handle, PROCS[index].handle) };
        let handle = if self_handle != 0 {
            self_handle
        } else {
            child_handle
        };
        if handle != 0 {
            let _ = rt::upcall_signal(handle, 1u32 << (signal - 1));
        }
    }
}

fn pipe_write(pipe_id: u32, reply: u32, data: &[u8], writer_pid: u32) {
    let index = pipe_id as usize;
    if index >= MAX_PIPES || !unsafe { PIPES[index].used } {
        send_done(reply, 1);
        return;
    }
    if unsafe { PIPES[index].readers == 0 } {
        send_done(reply, 1);
        signal_native_process(writer_pid, 13);
        return;
    }
    if unsafe { PIPES[index].pending_write_reply != 0 } {
        send_done(reply, 1);
        return;
    }
    let length = data.len();
    if length > MAX_APP_WRITE {
        send_done(reply, 1);
        return;
    }
    let current = unsafe { PIPES[index].length } as usize;
    if current + length <= PIPE_BUFFER {
        unsafe {
            let head = PIPES[index].head as usize;
            let mut i = 0usize;
            while i < length {
                PIPES[index].buffer[(head + current + i) % PIPE_BUFFER] = data[i];
                i += 1;
            }
            PIPES[index].length = (current + length) as u32;
        }
        send_done(reply, 0);
        pipe_complete_pending_read(index);
        return;
    }
    unsafe {
        PIPES[index].pending_write_reply = reply;
        PIPES[index].pending_write_len = length as u32;
        PIPES[index].pending_write_pid = writer_pid;
        let mut i = 0usize;
        while i < length {
            PIPES[index].pending_write_data[i] = data[i];
            i += 1;
        }
    }
}

fn pipe_close_ref(pipe_id: u32, read: bool) {
    let index = pipe_id as usize;
    if index >= MAX_PIPES || !unsafe { PIPES[index].used } {
        return;
    }
    unsafe {
        if read {
            PIPES[index].readers = PIPES[index].readers.saturating_sub(1);
        } else {
            PIPES[index].writers = PIPES[index].writers.saturating_sub(1);
        }
    }
    if unsafe { PIPES[index].readers == 0 } {
        let reply = unsafe { PIPES[index].pending_write_reply };
        let pending_pid = unsafe { PIPES[index].pending_write_pid };
        if reply != 0 {
            unsafe {
                PIPES[index].pending_write_reply = 0;
                PIPES[index].pending_write_len = 0;
                PIPES[index].pending_write_pid = 0;
            }
            send_done(reply, 1);
            signal_native_process(pending_pid, 13);
        }
    }
    if unsafe { PIPES[index].writers == 0 } {
        pipe_complete_pending_read(index);
    }
    if unsafe {
        PIPES[index].readers == 0
            && PIPES[index].writers == 0
            && PIPES[index].pending_read_reply == 0
            && PIPES[index].pending_write_reply == 0
    } {
        unsafe {
            PIPES[index] = EMPTY_PIPE;
        }
    }
}

fn handle_pipe(reply: u32) {
    let pipe_id = match pipe_alloc() {
        Some(id) => id,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let read_fd = match allocate_pipe_fd(pipe_id, true) {
        Some(fd) => fd,
        None => {
            pipe_close_ref(pipe_id, true);
            pipe_close_ref(pipe_id, false);
            send_done(reply, 1);
            return;
        }
    };
    let write_fd = match allocate_pipe_fd(pipe_id, false) {
        Some(fd) => fd,
        None => {
            let _ = close_app_fd(read_fd);
            pipe_close_ref(pipe_id, false);
            send_done(reply, 1);
            return;
        }
    };
    let mut result = rt::Message::new(rt::MSG_POSIX_PIPE_RESULT);
    result.words[0] = 0;
    result.words[1] = read_fd;
    result.words[2] = write_fd;
    result.len = 3;
    send(reply, &result);
}

fn net_call(request: &rt::Message) -> Option<rt::Message> {
    let net_request = unsafe { NET_REQUEST };
    let net_reply = unsafe { NET_REPLY };
    if net_request == 0 || net_reply == 0 {
        return None;
    }
    rt::endpoint_send_blocking(net_request, request).ok()?;
    rt::endpoint_recv_blocking(net_reply).ok()
}

fn net_close(net_id: u32) -> bool {
    let mut request = rt::Message::new(rt::MSG_NET_CLOSE);
    request.words[0] = net_id;
    request.len = 1;
    matches!(net_call(&request), Some(reply) if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0)
}

fn app_service_fd(app_fd: u32) -> Option<u32> {
    if app_fd < FIRST_APP_FD || app_fd >= FIRST_APP_FD + MAX_APP_FDS as u32 {
        return None;
    }
    let index = (app_fd - FIRST_APP_FD) as usize;
    unsafe {
        if APP_FDS[index].used
            && !APP_FDS[index].socket
            && APP_FDS[index].pipe == 0
            && APP_FDS[index].special == 0
        {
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
    let entry = unsafe {
        if !APP_FDS[index].used {
            return false;
        }
        APP_FDS[index]
    };
    unsafe {
        APP_FDS[index].used = false;
    }
    release_fd_entry(entry);
    true
}

fn client_by_pid(pid: u32) -> Option<usize> {
    let mut index = 0usize;
    while index < MAX_CLIENTS {
        if unsafe { CLIENTS[index].used && CLIENTS[index].pid == pid } {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn proc_by_native(pid: u32) -> Option<usize> {
    let mut index = 0usize;
    while index < MAX_PROCESSES {
        if unsafe { PROCS[index].used && PROCS[index].native_pid == pid } {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn proc_by_posix(pid: u32) -> Option<usize> {
    let mut index = 0usize;
    while index < MAX_PROCESSES {
        if unsafe { PROCS[index].used && PROCS[index].posix_pid == pid } {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn proc_ensure(native_pid: u32, ppid_native: u32) -> Option<usize> {
    if let Some(index) = proc_by_native(native_pid) {
        return Some(index);
    }
    let mut index = 0usize;
    while index < MAX_PROCESSES && unsafe { PROCS[index].used } {
        index += 1;
    }
    if index >= MAX_PROCESSES {
        return None;
    }
    let mut ppid_posix = 0u32;
    let mut mask = 0u32;
    let mut actions = [EMPTY_SIGNAL_ACTION; MAX_SIGNALS];
    if ppid_native != 0 {
        if let Some(parent) = proc_by_native(ppid_native) {
            unsafe {
                ppid_posix = PROCS[parent].posix_pid;
                mask = PROCS[parent].mask;
                actions = PROCS[parent].actions;
            }
        }
    }
    let posix_pid = unsafe {
        let next = NEXT_POSIX_PID;
        NEXT_POSIX_PID = if next >= 0x7fff_fffe { 1 } else { next + 1 };
        next
    };
    unsafe {
        PROCS[index] = Proc {
            used: true,
            native_pid,
            posix_pid,
            ppid_native,
            ppid_posix,
            handle: 0,
            exited: false,
            exit_code: 0,
            waiting: false,
            wait_target: 0,
            self_handle: 0,
            mask,
            actions,
        };
    }
    Some(index)
}

fn any_waiting() -> bool {
    let mut index = 0usize;
    while index < MAX_PROCESSES {
        if unsafe { PROCS[index].used && PROCS[index].waiting } {
            return true;
        }
        index += 1;
    }
    false
}

fn send_wait_result(reply: u32, pid: u32, code: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_WAIT_RESULT);
    message.words[0] = pid;
    message.words[1] = code;
    message.len = 2;
    send(reply, &message);
}

fn send_getpid_result(reply: u32, posix_pid: u32, ppid: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_PID);
    message.words[0] = posix_pid;
    message.words[1] = ppid;
    message.len = 2;
    send(reply, &message);
}

fn send_fork_result(reply: u32, child_pid: u32, parent_pid: u32, parent_ppid: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_PID);
    message.words[0] = child_pid;
    message.words[1] = parent_pid;
    message.words[2] = parent_ppid;
    message.len = 3;
    send(reply, &message);
}

fn find_exited_child(parent_native: u32, target: i32) -> Option<usize> {
    let mut index = 0usize;
    while index < MAX_PROCESSES {
        if unsafe {
            PROCS[index].used
                && PROCS[index].ppid_native == parent_native
                && PROCS[index].exited
                && (target < 0 || PROCS[index].posix_pid == target as u32)
        } {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn revoke_proc_self(pid: u32) {
    if let Some(index) = proc_by_native(pid) {
        let handle = unsafe { PROCS[index].self_handle };
        if handle != 0 {
            let _ = rt::cap_revoke(handle);
            unsafe {
                PROCS[index].self_handle = 0;
            }
        }
    }
}

fn reap_child(child_index: usize, reply: u32) -> bool {
    let child_native = unsafe { PROCS[child_index].native_pid };
    let child_pid = unsafe { PROCS[child_index].posix_pid };
    let code = unsafe { PROCS[child_index].exit_code };
    revoke_proc_self(child_native);
    send_wait_result(reply, child_pid, code);
    unsafe {
        PROCS[child_index] = EMPTY_PROC;
    }
    let _ = cleanup_client(child_native);
    true
}

fn resolve_waiters() {
    let mut parent_index = 0usize;
    while parent_index < MAX_PROCESSES {
        let (used, waiting, parent_native, target) = unsafe {
            (
                PROCS[parent_index].used,
                PROCS[parent_index].waiting,
                PROCS[parent_index].native_pid,
                PROCS[parent_index].wait_target,
            )
        };
        if used && waiting {
            if let Some(child_index) = find_exited_child(parent_native, target) {
                let reply = match client_by_pid(parent_native) {
                    Some(client) => unsafe { CLIENTS[client].reply },
                    None => 0,
                };
                unsafe {
                    PROCS[parent_index].waiting = false;
                }
                if reply != 0 {
                    let _ = reap_child(child_index, reply);
                } else {
                    let child_native = unsafe { PROCS[child_index].native_pid };
                    revoke_proc_self(child_native);
                    unsafe {
                        PROCS[child_index] = EMPTY_PROC;
                    }
                    let _ = cleanup_client(child_native);
                }
            }
        }
        parent_index += 1;
    }
}

fn poll_children() {
    let mut index = 0usize;
    while index < MAX_PROCESSES {
        let (used, handle, exited) =
            unsafe { (PROCS[index].used, PROCS[index].handle, PROCS[index].exited) };
        if used && handle != 0 && !exited {
            match rt::wait(handle) {
                Ok(code) => {
                    unsafe {
                        PROCS[index].exited = true;
                        PROCS[index].exit_code = code;
                        PROCS[index].handle = 0;
                    }
                    let _ = rt::cap_revoke(handle);
                }
                Err(rt::ERROR_WOULD_BLOCK) => {}
                Err(_) => {
                    let _ = rt::cap_revoke(handle);
                    unsafe {
                        PROCS[index].handle = 0;
                    }
                }
            }
        }
        index += 1;
    }
    resolve_waiters();
}

fn load_client(index: usize) {
    unsafe {
        let mut fd_index = 0usize;
        while fd_index < MAX_APP_FDS {
            APP_FDS[fd_index] = CLIENTS[index].fds[fd_index];
            fd_index += 1;
        }
        let mut cwd_index = 0usize;
        while cwd_index < MAX_CWD {
            CWD[cwd_index] = CLIENTS[index].cwd[cwd_index];
            cwd_index += 1;
        }
        CWD_LEN = CLIENTS[index].cwd_len;
        STAGED_LEN = CLIENTS[index].staged_len;
        STAGED_TOTAL = CLIENTS[index].staged_total;
        STDIO_FD = CLIENTS[index].stdio_fd;
        let mut staged_index = 0usize;
        while staged_index < MAX_APP_PATH {
            STAGED_PATH[staged_index] = CLIENTS[index].staged_path[staged_index];
            staged_index += 1;
        }
        let mut which = 0usize;
        while which < 2 {
            RENAME_LEN[which] = CLIENTS[index].rename_len[which];
            RENAME_TOTAL[which] = CLIENTS[index].rename_total[which];
            let mut rename_index = 0usize;
            while rename_index < MAX_APP_PATH {
                RENAME_PATH[which][rename_index] = CLIENTS[index].rename_paths[which][rename_index];
                rename_index += 1;
            }
            which += 1;
        }
    }
}

fn save_client(index: usize) {
    unsafe {
        let mut fd_index = 0usize;
        while fd_index < MAX_APP_FDS {
            CLIENTS[index].fds[fd_index] = APP_FDS[fd_index];
            fd_index += 1;
        }
        let mut cwd_index = 0usize;
        while cwd_index < MAX_CWD {
            CLIENTS[index].cwd[cwd_index] = CWD[cwd_index];
            cwd_index += 1;
        }
        CLIENTS[index].cwd_len = CWD_LEN;
        CLIENTS[index].staged_len = STAGED_LEN;
        CLIENTS[index].staged_total = STAGED_TOTAL;
        CLIENTS[index].stdio_fd = STDIO_FD;
        let mut staged_index = 0usize;
        while staged_index < MAX_APP_PATH {
            CLIENTS[index].staged_path[staged_index] = STAGED_PATH[staged_index];
            staged_index += 1;
        }
        let mut which = 0usize;
        while which < 2 {
            CLIENTS[index].rename_len[which] = RENAME_LEN[which];
            CLIENTS[index].rename_total[which] = RENAME_TOTAL[which];
            let mut rename_index = 0usize;
            while rename_index < MAX_APP_PATH {
                CLIENTS[index].rename_paths[which][rename_index] = RENAME_PATH[which][rename_index];
                rename_index += 1;
            }
            which += 1;
        }
    }
}

fn clone_client_from_parent(child_pid: u32, parent_pid: u32) -> Option<usize> {
    if let Some(index) = client_by_pid(child_pid) {
        return Some(index);
    }
    let mut index = 0usize;
    while index < MAX_CLIENTS && unsafe { CLIENTS[index].used } {
        index += 1;
    }
    if index >= MAX_CLIENTS {
        return None;
    }
    let mut client = EMPTY_CLIENT;
    client.used = true;
    client.pid = child_pid;
    client.ppid = parent_pid;
    client.cwd[0] = b'/';
    client.cwd_len = 1;
    if let Some(parent) = client_by_pid(parent_pid) {
        unsafe {
            let mut fd_index = 0usize;
            while fd_index < MAX_APP_FDS {
                if CLIENTS[parent].fds[fd_index].used && !CLIENTS[parent].fds[fd_index].socket {
                    client.fds[fd_index] = CLIENTS[parent].fds[fd_index];
                    if CLIENTS[parent].fds[fd_index].special != 0 {
                        // Pseudo-device fd: no backing service reference.
                    } else if CLIENTS[parent].fds[fd_index].pipe != 0 {
                        let entry = CLIENTS[parent].fds[fd_index];
                        pipe_clone_ref(entry.service_fd, entry.pipe == 1);
                    } else {
                        ref_service_fd(CLIENTS[parent].fds[fd_index].service_fd);
                    }
                }
                fd_index += 1;
            }
            client.cwd = CLIENTS[parent].cwd;
            client.cwd_len = CLIENTS[parent].cwd_len;
            client.stdio_fd = CLIENTS[parent].stdio_fd;
        }
    }
    unsafe {
        CLIENTS[index] = client;
    }
    Some(index)
}

fn activate_client(pid: u32, ppid: u32) -> Option<usize> {
    if proc_ensure(pid, ppid).is_none() {
        return None;
    }
    if let Some(index) = client_by_pid(pid) {
        load_client(index);
        return Some(index);
    }
    let index = clone_client_from_parent(pid, ppid)?;
    load_client(index);
    Some(index)
}

fn cleanup_client(pid: u32) {
    if let Some(index) = client_by_pid(pid) {
        let mut fd_index = 0usize;
        while fd_index < MAX_APP_FDS {
            let entry = unsafe { CLIENTS[index].fds[fd_index] };
            if entry.used {
                release_fd_entry(entry);
                unsafe {
                    CLIENTS[index].fds[fd_index].used = false;
                }
            }
            fd_index += 1;
        }
        let reply = unsafe { CLIENTS[index].reply };
        if reply != 0 {
            let _ = rt::cap_revoke(reply);
        }
        unsafe {
            CLIENTS[index].used = false;
        }
    }
}

fn handle_open(reply_endpoint: u32, message: &rt::Message) {
    let flags = message.words[1];
    let mut path = [0u8; 256];
    let length = match take_path(message, &mut path) {
        Some(length) => length,
        None => {
            send_fd(reply_endpoint, None);
            return;
        }
    };
    let mut absolute = [0u8; 256];
    let absolute_length = match app_absolute(&path[..length], &mut absolute) {
        Some(value) => value,
        None => {
            send_fd(reply_endpoint, None);
            return;
        }
    };
    let absolute_path = &absolute[..absolute_length];
    if absolute_path == b"/dev/null"
        || absolute_path == b"/dev/zero"
        || absolute_path == b"/dev/console"
    {
        let kind = if absolute_path == b"/dev/null" {
            1
        } else if absolute_path == b"/dev/zero" {
            2
        } else {
            3
        };
        match allocate_special_fd(kind) {
            Some(fd) => send_fd(reply_endpoint, Some(fd)),
            None => send_fd(reply_endpoint, None),
        }
        return;
    }
    let service_fd = match fs_open(absolute_path, flags) {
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
    if let Some(kind) = app_special_fd(app_fd) {
        if kind == 3 {
            if !console_read(reply_endpoint) {
                send_done(reply_endpoint, 1);
            }
        } else if kind == 1 {
            send_data(reply_endpoint, &[]);
        } else {
            let limit = if maximum > MAX_APP_READ {
                MAX_APP_READ
            } else {
                maximum
            };
            let buffer = [0u8; MAX_APP_READ];
            send_data(reply_endpoint, &buffer[..limit]);
        }
        return;
    }
    if let Some((pipe_id, read)) = app_pipe_fd(app_fd) {
        if !read {
            send_done(reply_endpoint, 1);
        } else {
            pipe_read(pipe_id, maximum, reply_endpoint);
        }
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

fn console_write(bytes: &[u8]) -> bool {
    let output = unsafe { CONSOLE_OUT };
    if output == 0 {
        return false;
    }
    let mut offset = 0usize;
    while offset < bytes.len() {
        let mut chunk = bytes.len() - offset;
        if chunk > 52 {
            chunk = 52;
        }
        let message = match rt::output_message(&bytes[offset..offset + chunk]) {
            Some(message) => message,
            None => return false,
        };
        if rt::endpoint_send_blocking(output, &message).is_err() {
            return false;
        }
        offset += chunk;
    }
    true
}

fn console_read(reply_endpoint: u32) -> bool {
    let input = unsafe { CONSOLE_IN };
    if input == 0 {
        return false;
    }
    match rt::endpoint_recv_blocking(input) {
        Ok(message) => match rt::input_byte(&message) {
            Some(byte) => {
                send_data(reply_endpoint, &[byte]);
                true
            }
            None => false,
        },
        Err(_) => false,
    }
}

fn handle_write(reply_endpoint: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let length = message.words[1] as usize;
    if length > MAX_APP_WRITE {
        send_done(reply_endpoint, 1);
        return;
    }
    if let Some(kind) = app_special_fd(app_fd) {
        if kind == 3 {
            let mut buffer = [0u8; MAX_APP_WRITE];
            if !message_bytes(message, 2, length, &mut buffer) {
                send_done(reply_endpoint, 1);
                return;
            }
            send_done(
                reply_endpoint,
                if console_write(&buffer[..length]) {
                    0
                } else {
                    1
                },
            );
        } else {
            send_done(reply_endpoint, 0);
        }
        return;
    }
    if let Some((pipe_id, read)) = app_pipe_fd(app_fd) {
        if read {
            send_done(reply_endpoint, 1);
            return;
        }
        let mut buffer = [0u8; MAX_APP_WRITE];
        if !message_bytes(message, 2, length, &mut buffer) {
            send_done(reply_endpoint, 1);
            return;
        }
        pipe_write(
            pipe_id,
            reply_endpoint,
            &buffer[..length],
            message.words[12],
        );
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

fn take_path(message: &rt::Message, out: &mut [u8; 256]) -> Option<usize> {
    let length = message.words[0] as usize;
    if length == 0 {
        let staged = unsafe { STAGED_LEN };
        if staged == 0 || staged > MAX_APP_PATH {
            return None;
        }
        let mut index = 0usize;
        while index < staged {
            out[index] = unsafe { STAGED_PATH[index] };
            index += 1;
        }
        unsafe {
            STAGED_LEN = 0;
            STAGED_TOTAL = 0;
        }
        return Some(staged);
    }
    if length > MAX_INLINE_PATH || length > out.len() {
        return None;
    }
    if !message_bytes(message, 2, length, out) {
        return None;
    }
    Some(length)
}

fn path_message(
    reply_endpoint: u32,
    message: &rt::Message,
    _maximum: usize,
) -> Option<([u8; 256], usize)> {
    let mut path = [0u8; 256];
    let length = take_path(message, &mut path)?;
    let mut absolute = [0u8; 256];
    let absolute_length = app_absolute(&path[..length], &mut absolute)?;
    let _ = reply_endpoint;
    Some((absolute, absolute_length))
}

fn synthetic_dev_stats(path: &[u8]) -> Option<(u32, u32)> {
    match path {
        b"/dev" => Some((0o040755, 0)),
        b"/dev/null" | b"/dev/zero" | b"/dev/console" => Some((0o020666, 0)),
        b"/dev/block0" => Some((0o060444, 0)),
        _ => None,
    }
}

fn handle_list(reply_endpoint: u32, message: &rt::Message) {
    let (path, length) = match path_message(reply_endpoint, message, MAX_APP_PATH) {
        Some(value) => value,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    if &path[..length] == b"/dev" || &path[..length] == b"/dev/" {
        send_name(reply_endpoint, b"null");
        send_name(reply_endpoint, b"zero");
        send_name(reply_endpoint, b"console");
        send_name(reply_endpoint, b"block0");
        send_done(reply_endpoint, 0);
        return;
    }
    if !copy_shared_path(&path[..length]) {
        send_done(reply_endpoint, 1);
        return;
    }
    let mut request = rt::Message::new(rt::MSG_FS_LIST_PATH);
    request.words[0] = length as u32;
    request.len = 1;
    if rt::endpoint_send_blocking(rt::BOOTSTRAP_CAP0, &request).is_err() {
        send_done(reply_endpoint, 1);
        return;
    }
    let mut part_name = [0u8; MAX_LONG_NAME];
    loop {
        let reply = match rt::endpoint_recv_blocking(rt::BOOTSTRAP_CAP1) {
            Ok(reply) => reply,
            Err(_) => {
                send_done(reply_endpoint, 1);
                return;
            }
        };
        if reply.tag == rt::MSG_FS_NAME {
            let name_length = reply.words[0] as usize;
            if name_length > MAX_INLINE_NAME {
                continue;
            }
            let mut name = [0u8; MAX_INLINE_NAME];
            if !message_bytes(&reply, 1, name_length, &mut name) {
                continue;
            }
            send_name(reply_endpoint, &name[..name_length]);
        } else if reply.tag == rt::MSG_FS_NAME_PART {
            let total = reply.words[0] as usize;
            let offset = reply.words[1] as usize;
            let chunk = reply.words[2] as usize;
            if total == 0
                || total > MAX_LONG_NAME
                || chunk == 0
                || chunk > NAME_CHUNK
                || offset + chunk > total
            {
                continue;
            }
            if !message_bytes(&reply, 3, chunk, &mut part_name[offset..offset + chunk]) {
                continue;
            }
            if offset + chunk == total {
                send_name(reply_endpoint, &part_name[..total]);
            }
        } else if reply.tag == rt::MSG_FS_DONE {
            send_done(reply_endpoint, reply.words[0]);
            return;
        } else {
            send_done(reply_endpoint, 1);
            return;
        }
    }
}

fn handle_chdir(reply_endpoint: u32, message: &rt::Message) {
    let (path, length) = match path_message(reply_endpoint, message, MAX_APP_PATH) {
        Some(value) => value,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    let (mode, _size) = match fs_stats(&path[..length]) {
        Some(value) => value,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    if (mode & 0o170000) != 0o040000 || length > MAX_CWD {
        send_done(reply_endpoint, 1);
        return;
    }
    unsafe {
        let mut index = 0usize;
        while index < length {
            CWD[index] = path[index];
            index += 1;
        }
        CWD_LEN = length;
    }
    send_done(reply_endpoint, 0);
}

fn handle_getcwd(reply_endpoint: u32) {
    let length = unsafe { CWD_LEN };
    if length <= MAX_APP_READ {
        let mut cwd = [0u8; MAX_APP_READ];
        unsafe {
            let mut index = 0usize;
            while index < length {
                cwd[index] = CWD[index];
                index += 1;
            }
        }
        send_data(reply_endpoint, &cwd[..length]);
        return;
    }
    let mut offset = 0usize;
    while offset < length {
        let mut chunk = length - offset;
        if chunk > 44 {
            chunk = 44;
        }
        let mut message = rt::Message::new(rt::MSG_POSIX_DATA_PART);
        message.words[0] = length as u32;
        message.words[1] = offset as u32;
        message.words[2] = chunk as u32;
        let mut index = 0usize;
        while index < chunk {
            message.words[3 + index / 4] |=
                (unsafe { CWD[offset + index] } as u32) << ((index % 4) * 8);
            index += 1;
        }
        message.len = 3 + ((chunk as u32 + 3) / 4);
        send(reply_endpoint, &message);
        offset += chunk;
    }
}

fn handle_mkdir(reply_endpoint: u32, message: &rt::Message) {
    let (path, length) = match path_message(reply_endpoint, message, MAX_APP_PATH) {
        Some(value) => value,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    send_done(
        reply_endpoint,
        if fs_mkdir(&path[..length]) { 0 } else { 1 },
    );
}

fn handle_unlink(reply_endpoint: u32, message: &rt::Message) {
    let (path, length) = match path_message(reply_endpoint, message, MAX_APP_PATH) {
        Some(value) => value,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    let (mode, _size) = match fs_stats(&path[..length]) {
        Some(value) => value,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    if (mode & 0o170000) == 0o040000 {
        send_done(reply_endpoint, 1);
        return;
    }
    send_done(
        reply_endpoint,
        if fs_remove(&path[..length]) { 0 } else { 1 },
    );
}

fn handle_rmdir(reply_endpoint: u32, message: &rt::Message) {
    let (path, length) = match path_message(reply_endpoint, message, MAX_APP_PATH) {
        Some(value) => value,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    let (mode, _size) = match fs_stats(&path[..length]) {
        Some(value) => value,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    if (mode & 0o170000) != 0o040000 {
        send_done(reply_endpoint, 1);
        return;
    }
    send_done(
        reply_endpoint,
        if fs_remove(&path[..length]) { 0 } else { 1 },
    );
}

fn update_cwd_after_rename(old_path: &[u8], new_path: &[u8]) {
    let old_length = old_path.len();
    let new_length = new_path.len();
    if old_length == 0 || new_length == 0 {
        return;
    }
    unsafe {
        let cwd_length = CWD_LEN;
        if cwd_length < old_length
            || &CWD[..old_length] != old_path
            || (cwd_length > old_length && CWD[old_length] != b'/')
        {
            return;
        }
        let suffix_length = cwd_length - old_length;
        let updated_length = new_length + suffix_length;
        if updated_length > MAX_CWD {
            return;
        }
        let mut updated = [0u8; MAX_CWD];
        let mut index = 0usize;
        while index < new_length {
            updated[index] = new_path[index];
            index += 1;
        }
        let mut suffix = 0usize;
        while suffix < suffix_length {
            updated[new_length + suffix] = CWD[old_length + suffix];
            suffix += 1;
        }
        let mut index = 0usize;
        while index < updated_length {
            CWD[index] = updated[index];
            index += 1;
        }
        CWD_LEN = updated_length;
    }
}

fn handle_rename(reply_endpoint: u32) {
    let old_len = unsafe { RENAME_LEN[0] };
    let new_len = unsafe { RENAME_LEN[1] };
    if old_len == 0 || old_len > MAX_APP_PATH || new_len == 0 || new_len > MAX_APP_PATH {
        send_done(reply_endpoint, 1);
        unsafe {
            RENAME_LEN = [0; 2];
            RENAME_TOTAL = [0; 2];
        }
        return;
    }
    let mut old_absolute = [0u8; 256];
    let mut new_absolute = [0u8; 256];
    let old_absolute_len =
        app_absolute(unsafe { &RENAME_PATH[0][..old_len] }, &mut old_absolute);
    let new_absolute_len =
        app_absolute(unsafe { &RENAME_PATH[1][..new_len] }, &mut new_absolute);
    let ok = match (old_absolute_len, new_absolute_len) {
        (Some(old_length), Some(new_length)) => {
            let ok = fs_rename(
                &old_absolute[..old_length],
                &new_absolute[..new_length],
            );
            if ok {
                update_cwd_after_rename(
                    &old_absolute[..old_length],
                    &new_absolute[..new_length],
                );
            }
            ok
        }
        _ => false,
    };
    send_done(reply_endpoint, if ok { 0 } else { 1 });
    unsafe {
        RENAME_LEN = [0; 2];
        RENAME_TOTAL = [0; 2];
    }
}

fn handle_bind(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let port = message.words[1];
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let mut request = rt::Message::new(rt::MSG_NET_BIND);
    request.words[0] = net_id;
    request.words[1] = port;
    request.len = 2;
    let ok = matches!(net_call(&request), Some(reply) if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0);
    send_done(reply, if ok { 0 } else { 1 });
}

fn handle_sendto(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let address = message.words[1];
    let port = message.words[2];
    let length = message.words[3] as usize;
    if length > MAX_SOCKET_SENDTO {
        send_done(reply, 1);
        return;
    }
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let mut buffer = [0u8; MAX_SOCKET_SENDTO];
    if !message_bytes(message, 4, length, &mut buffer) {
        send_done(reply, 1);
        return;
    }
    let sh = shared();
    let mut index = 0usize;
    while index < length {
        sh[index] = buffer[index];
        index += 1;
    }
    let mut request = rt::Message::new(rt::MSG_NET_SENDTO);
    request.words[0] = net_id;
    request.words[1] = address;
    request.words[2] = port;
    request.words[3] = length as u32;
    request.len = 4;
    let ok = matches!(net_call(&request), Some(reply) if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0);
    send_done(reply, if ok { 0 } else { 1 });
}

fn handle_recvfrom(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let maximum = message.words[1] as usize;
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    if maximum == 0 {
        send_data_from(reply, &[], 0, 0);
        return;
    }
    let limit = if maximum > MAX_SOCKET_RECVFROM {
        MAX_SOCKET_RECVFROM
    } else {
        maximum
    };
    let mut request = rt::Message::new(rt::MSG_NET_RECV);
    request.words[0] = net_id;
    request.words[1] = limit as u32;
    request.len = 2;
    let reply_message = match net_call(&request) {
        Some(reply) if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0 => reply,
        _ => {
            send_done(reply, 1);
            return;
        }
    };
    let length = core::cmp::min(reply_message.words[1] as usize, limit);
    let mut buffer = [0u8; MAX_SOCKET_RECVFROM];
    let sh = shared();
    let mut index = 0usize;
    while index < length {
        buffer[index] = sh[index];
        index += 1;
    }
    let address = reply_message.words[2];
    let port = reply_message.words[3];
    send_data_from(reply, &buffer[..length], address, port);
}

fn handle_listen(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let backlog = message.words[1];
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let mut request = rt::Message::new(rt::MSG_NET_LISTEN);
    request.words[0] = net_id;
    request.words[1] = backlog;
    request.len = 2;
    let ok = matches!(net_call(&request), Some(reply) if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0);
    send_done(reply, if ok { 0 } else { 1 });
}

fn send_poll_result(reply: u32, ready: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_DONE);
    message.words[0] = 0;
    message.words[1] = ready;
    message.len = 2;
    send(reply, &message);
}

fn send_name_result(reply: u32, address: u32, port: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_DONE);
    message.words[0] = 0;
    message.words[1] = address;
    message.words[2] = port;
    message.len = 3;
    send(reply, &message);
}

fn handle_name(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let want_peer = message.words[1];
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let mut request = rt::Message::new(rt::MSG_NET_NAME);
    request.words[0] = net_id;
    request.words[1] = want_peer;
    request.len = 2;
    match net_call(&request) {
        Some(answer) if answer.tag == rt::MSG_NET_REPLY && answer.words[0] == 0 => {
            send_name_result(reply, answer.words[1], answer.words[2]);
        }
        _ => send_done(reply, 1),
    }
}

fn handle_shutdown(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let how = message.words[1];
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let mut request = rt::Message::new(rt::MSG_NET_SHUTDOWN);
    request.words[0] = net_id;
    request.words[1] = how;
    request.len = 2;
    let ok = matches!(net_call(&request), Some(answer) if answer.tag == rt::MSG_NET_REPLY && answer.words[0] == 0);
    send_done(reply, if ok { 0 } else { 1 });
}

fn send_stat_result(reply: u32, status: u32, mode: u32, size: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_STAT_RESULT);
    message.words[0] = status;
    message.words[1] = mode;
    message.words[2] = size;
    message.len = 3;
    send(reply, &message);
}

fn handle_stat(reply: u32, message: &rt::Message) {
    let (path, length) = match path_message(reply, message, MAX_APP_PATH) {
        Some(value) => value,
        None => {
            send_stat_result(reply, 1, 0, 0);
            return;
        }
    };
    match synthetic_dev_stats(&path[..length]).or_else(|| fs_stats(&path[..length])) {
        Some((mode, size)) => send_stat_result(reply, 0, mode, size),
        None => send_stat_result(reply, 1, 0, 0),
    }
}

fn handle_fstat(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let result = if app_special_fd(app_fd).is_some() {
        Some((0o020666, 0))
    } else if app_pipe_fd(app_fd).is_some() {
        Some((0o010600, 0))
    } else if app_socket_fd(app_fd).is_some() {
        Some((0o140600, 0))
    } else if let Some(service_fd) = app_service_fd(app_fd) {
        fs_stat_fd(service_fd)
    } else {
        None
    };
    match result {
        Some((mode, size)) => send_stat_result(reply, 0, mode, size),
        None => send_stat_result(reply, 1, 0, 0),
    }
}

fn send_done_value(reply: u32, status: u32, value: u32) {
    let mut message = rt::Message::new(rt::MSG_POSIX_DONE);
    message.words[0] = status;
    message.words[1] = value;
    message.len = 2;
    send(reply, &message);
}

fn handle_lseek(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let offset = message.words[1] as i32;
    let whence = message.words[2];
    if app_special_fd(app_fd).is_some() {
        send_done_value(reply, 0, 0);
        return;
    }
    if app_pipe_fd(app_fd).is_some() || app_socket_fd(app_fd).is_some() {
        send_done_value(reply, 1, 0);
        return;
    }
    let service_fd = match app_service_fd(app_fd) {
        Some(service_fd) => service_fd,
        None => {
            send_done_value(reply, 1, 0);
            return;
        }
    };
    match fs_lseek(service_fd, offset, whence) {
        Some(value) => send_done_value(reply, 0, value),
        None => send_done_value(reply, 1, 0),
    }
}

fn handle_poll(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    if let Some((pipe_id, read)) = app_pipe_fd(app_fd) {
        let mut ready = 0u32;
        if pipe_id < MAX_PIPES as u32 {
            let index = pipe_id as usize;
            let (length, readers, writers) = unsafe {
                (
                    PIPES[index].length,
                    PIPES[index].readers,
                    PIPES[index].writers,
                )
            };
            if read {
                if length > 0 || writers == 0 {
                    ready |= 1;
                }
            } else if readers > 0 && (length as usize) < PIPE_BUFFER {
                ready |= 4;
            }
        }
        send_poll_result(reply, ready);
        return;
    }
    if app_special_fd(app_fd).is_some() {
        send_poll_result(reply, 1 | 4);
        return;
    }
    if app_service_fd(app_fd).is_some() {
        send_poll_result(reply, 1 | 4);
        return;
    }
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let mut request = rt::Message::new(rt::MSG_NET_POLL);
    request.words[0] = net_id;
    request.len = 1;
    match net_call(&request) {
        Some(answer) if answer.tag == rt::MSG_NET_REPLY && answer.words[0] == 0 => {
            send_poll_result(reply, answer.words[1]);
        }
        _ => send_done(reply, 1),
    }
}

fn handle_accept(reply: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_fd(reply, None);
            return;
        }
    };
    let mut request = rt::Message::new(rt::MSG_NET_ACCEPT);
    request.words[0] = net_id;
    request.len = 1;
    let (accepted, address, port) = match net_call(&request) {
        Some(answer) if answer.tag == rt::MSG_NET_REPLY && answer.words[0] == 0 => {
            (answer.words[1], answer.words[2], answer.words[3])
        }
        Some(answer) if answer.tag == rt::MSG_NET_REPLY && answer.words[0] == 2 => {
            send_done(reply, 2);
            return;
        }
        _ => {
            send_fd(reply, None);
            return;
        }
    };
    match allocate_socket_fd(accepted) {
        Some(fd) => send_fd_from(reply, Some(fd), address, port),
        None => {
            let _ = net_close(accepted);
            send_fd(reply, None);
        }
    }
}

fn handle_socket(reply_endpoint: u32, message: &rt::Message) {
    let kind = message.words[0];
    if kind != 1 && kind != 2 {
        send_fd(reply_endpoint, None);
        return;
    }
    let mut request = rt::Message::new(rt::MSG_NET_SOCKET);
    request.words[0] = kind;
    request.len = 1;
    let reply = match net_call(&request) {
        Some(reply) if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0 => reply,
        _ => {
            send_fd(reply_endpoint, None);
            return;
        }
    };
    let net_id = reply.words[1];
    match allocate_socket_fd(net_id) {
        Some(fd) => send_fd(reply_endpoint, Some(fd)),
        None => {
            let _ = net_close(net_id);
            send_fd(reply_endpoint, None);
        }
    }
}

fn handle_connect(reply_endpoint: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    let mut request = rt::Message::new(rt::MSG_NET_CONNECT);
    request.words[0] = net_id;
    request.words[1] = message.words[1];
    request.words[2] = message.words[2];
    request.len = 3;
    let ok = matches!(net_call(&request), Some(reply) if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0);
    send_done(reply_endpoint, if ok { 0 } else { 1 });
}

fn handle_send(reply_endpoint: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    let length = message.words[1] as usize;
    if length > MAX_APP_WRITE {
        send_done(reply_endpoint, 1);
        return;
    }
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
    let mut request = rt::Message::new(rt::MSG_NET_SEND);
    request.words[0] = net_id;
    request.words[1] = length as u32;
    request.len = 2;
    let ok = matches!(net_call(&request), Some(reply) if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0);
    send_done(reply_endpoint, if ok { 0 } else { 1 });
}

fn handle_recv(reply_endpoint: u32, message: &rt::Message) {
    let app_fd = message.words[0];
    let net_id = match app_socket_fd(app_fd) {
        Some(id) => id,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    let maximum = message.words[1] as usize;
    if maximum == 0 {
        send_data(reply_endpoint, &[]);
        return;
    }
    let limit = if maximum > MAX_APP_READ {
        MAX_APP_READ
    } else {
        maximum
    };
    let mut request = rt::Message::new(rt::MSG_NET_RECV);
    request.words[0] = net_id;
    request.words[1] = limit as u32;
    request.len = 2;
    let reply = match net_call(&request) {
        Some(reply) if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0 => reply,
        _ => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    let length = core::cmp::min(reply.words[1] as usize, limit);
    let sh = shared();
    let mut buffer = [0u8; MAX_APP_READ];
    let mut index = 0usize;
    while index < length {
        buffer[index] = sh[index];
        index += 1;
    }
    send_data(reply_endpoint, &buffer[..length]);
}

fn handle_getpid(reply: u32, client_index: usize) {
    let native_pid = unsafe { CLIENTS[client_index].pid };
    let ppid = unsafe { CLIENTS[client_index].ppid };
    let proc_index = match proc_ensure(native_pid, ppid) {
        Some(index) => index,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let (posix_pid, posix_ppid) =
        unsafe { (PROCS[proc_index].posix_pid, PROCS[proc_index].ppid_posix) };
    send_getpid_result(reply, posix_pid, posix_ppid);
}

fn handle_fork_child(reply: u32, message: &rt::Message, capability: u32) {
    if capability == 0 {
        send_done(reply, 1);
        return;
    }
    let parent_native = message.words[12];
    let parent_ppid_native = message.words[13];
    let parent_proc = match proc_ensure(parent_native, parent_ppid_native) {
        Some(index) => index,
        None => {
            let _ = rt::cap_revoke(capability);
            send_done(reply, 1);
            return;
        }
    };
    let child_native = match rt::process_pid(capability) {
        Ok(pid) if pid != 0 => pid,
        _ => {
            let _ = rt::cap_revoke(capability);
            send_done(reply, 1);
            return;
        }
    };
    let child_proc = match proc_ensure(child_native, parent_native) {
        Some(index) => index,
        None => {
            let _ = rt::cap_revoke(capability);
            send_done(reply, 1);
            return;
        }
    };
    if unsafe { PROCS[child_proc].handle != 0 } {
        let _ = rt::cap_revoke(capability);
        send_done(reply, 1);
        return;
    }
    let (parent_pid, parent_ppid, child_pid) = unsafe {
        let parent_pid = PROCS[parent_proc].posix_pid;
        let parent_ppid = PROCS[parent_proc].ppid_posix;
        PROCS[child_proc].ppid_native = parent_native;
        PROCS[child_proc].ppid_posix = parent_pid;
        PROCS[child_proc].handle = capability;
        (parent_pid, parent_ppid, PROCS[child_proc].posix_pid)
    };
    let _ = clone_client_from_parent(child_native, parent_native);
    send_fork_result(reply, child_pid, parent_pid, parent_ppid);
}

fn handle_wait(reply: u32, message: &rt::Message) {
    poll_children();
    let parent_native = message.words[12];
    let target = message.words[0] as i32;
    let options = message.words[1];
    let parent_proc = match proc_by_native(parent_native) {
        Some(index) => index,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let mut has_child = false;
    let mut index = 0usize;
    while index < MAX_PROCESSES {
        let is_child = unsafe {
            PROCS[index].used
                && PROCS[index].ppid_native == parent_native
                && (target < 0 || PROCS[index].posix_pid == target as u32)
        };
        if is_child {
            if unsafe { PROCS[index].handle != 0 || PROCS[index].exited } {
                has_child = true;
            }
            if unsafe { PROCS[index].exited } {
                let _ = reap_child(index, reply);
                return;
            }
        }
        index += 1;
    }
    if !has_child {
        send_done(reply, 1);
        return;
    }
    if options & 1 != 0 {
        send_wait_result(reply, 0, 0);
        return;
    }
    unsafe {
        PROCS[parent_proc].waiting = true;
        PROCS[parent_proc].wait_target = target;
    }
}

fn handle_stdio_reset(reply: u32, message: &rt::Message) {
    let fd = message.words[0];
    if fd >= 3 {
        send_done(reply, 1);
        return;
    }
    let previous = unsafe { STDIO_FD[fd as usize] };
    unsafe {
        STDIO_FD[fd as usize] = 0;
    }
    if previous != 0 {
        let _ = close_app_fd(previous);
    }
    send_done(reply, 0);
}

fn handle_dup2(reply: u32, message: &rt::Message) {
    let old_fd = message.words[0];
    let new_fd = message.words[1];
    if new_fd >= 3 {
        if new_fd >= FIRST_APP_FD + MAX_APP_FDS as u32 {
            send_done(reply, 1);
            return;
        }
        if old_fd == new_fd {
            let index = (new_fd - FIRST_APP_FD) as usize;
            if unsafe { APP_FDS[index].used } {
                send_done(reply, 0);
            } else {
                send_done(reply, 1);
            }
            return;
        }
        let source = match dup_source(old_fd) {
            Some(entry) => entry,
            None => {
                send_done(reply, 1);
                return;
            }
        };
        let index = (new_fd - FIRST_APP_FD) as usize;
        if unsafe { APP_FDS[index].used } {
            let old_entry = unsafe { APP_FDS[index] };
            unsafe {
                APP_FDS[index].used = false;
            }
            release_fd_entry(old_entry);
        }
        unsafe {
            APP_FDS[index] = source;
        }
        ref_app_fd(source);
        send_done(reply, 0);
        return;
    }
    // A stdio slot owns a private app-fd entry. Copy the source description
    // instead of aliasing it so closing the source fd (or restoring an older
    // stdio fd) cannot leave stdio pointing at a freed table slot.
    let source = match dup_source(old_fd) {
        Some(entry) => entry,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let duplicate = match allocate_dup(source) {
        Some(fd) => fd,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let previous = unsafe { STDIO_FD[new_fd as usize] };
    unsafe {
        STDIO_FD[new_fd as usize] = duplicate;
    }
    if previous != 0 {
        let _ = close_app_fd(previous);
    }
    send_done_value(reply, 0, duplicate);
}

fn handle_exec_reset(reply: u32, client_index: usize) {
    let native_pid = unsafe { CLIENTS[client_index].pid };
    if let Some(proc_index) = proc_by_native(native_pid) {
        unsafe {
            let mut index = 0usize;
            while index < MAX_SIGNALS {
                if PROCS[proc_index].actions[index].handler > 1 {
                    PROCS[proc_index].actions[index].handler = 0;
                    PROCS[proc_index].actions[index].flags = 0;
                    PROCS[proc_index].actions[index].mask = 0;
                }
                index += 1;
            }
        }
    }
    send_done(reply, 0);
}

fn handle_kill(reply: u32, message: &rt::Message) {
    let target_pid = message.words[0] as i32;
    let signal = message.words[1];
    if target_pid <= 0 || signal == 0 || signal >= MAX_SIGNALS as u32 {
        send_done(reply, 1);
        return;
    }
    let target = match proc_by_posix(target_pid as u32) {
        Some(index) => index,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let (self_handle, child_handle, exited) = unsafe {
        (
            PROCS[target].self_handle,
            PROCS[target].handle,
            PROCS[target].exited,
        )
    };
    if exited {
        send_done(reply, 1);
        return;
    }
    let handle = if self_handle != 0 {
        self_handle
    } else {
        child_handle
    };
    if handle == 0 {
        send_done(reply, 1);
        return;
    }
    let bit = 1u32 << (signal - 1);
    let result = rt::upcall_signal(handle, bit);
    send_done(reply, if result.is_ok() { 0 } else { 1 });
}

fn handle_sigaction(reply: u32, message: &rt::Message, client_index: usize) {
    let signal = message.words[0];
    if signal == 0 || signal >= MAX_SIGNALS as u32 || signal == 9 || signal == 19 {
        send_done(reply, 1);
        return;
    }
    let native_pid = unsafe { CLIENTS[client_index].pid };
    let proc_index = match proc_by_native(native_pid) {
        Some(index) => index,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let mut old = unsafe { PROCS[proc_index].actions[(signal - 1) as usize] };
    old.mask &= 0x7fff_ffff;
    if message.words[5] != 0 {
        let action = SignalAction {
            handler: ((message.words[2] as u64) << 32) | message.words[1] as u64,
            flags: message.words[3],
            mask: message.words[4] & 0x7fff_ffff,
        };
        unsafe {
            PROCS[proc_index].actions[(signal - 1) as usize] = action;
        }
    }
    let mut result = rt::Message::new(rt::MSG_POSIX_SIGACTION_RESULT);
    result.words[0] = old.handler as u32;
    result.words[1] = (old.handler >> 32) as u32;
    result.words[2] = old.flags;
    result.words[3] = old.mask;
    result.len = 4;
    send(reply, &result);
}

fn handle_sigprocmask(reply: u32, message: &rt::Message, client_index: usize) {
    let how = message.words[0];
    let set = message.words[1];
    let has_set = message.words[2] != 0;
    let native_pid = unsafe { CLIENTS[client_index].pid };
    let proc_index = match proc_by_native(native_pid) {
        Some(index) => index,
        None => {
            send_done(reply, 1);
            return;
        }
    };
    let old = unsafe { PROCS[proc_index].mask } & 0x7fff_ffff;
    let mut new = old;
    if has_set {
        let set = set & 0x7fff_ffff;
        match how {
            0 => new |= set,
            1 => new &= !set,
            2 => new = set,
            _ => {
                send_done(reply, 1);
                return;
            }
        }
    }
    // SIGKILL (9) and SIGSTOP (19) are never blockable.
    new &= !((1u32 << 8) | (1u32 << 18));
    new &= 0x7fff_ffff;
    unsafe {
        PROCS[proc_index].mask = new;
    }
    let mut result = rt::Message::new(rt::MSG_POSIX_SIGMASK_RESULT);
    result.words[0] = old;
    result.words[1] = new;
    result.len = 2;
    send(reply, &result);
}

fn handle_signal_action(reply_cap: u32, message: &rt::Message, client_index: usize) {
    if reply_cap == 0 {
        return;
    }
    let signal = message.words[0];
    if signal == 0 || signal >= MAX_SIGNALS as u32 {
        send_done(reply_cap, 1);
        let _ = rt::cap_revoke(reply_cap);
        return;
    }
    let native_pid = unsafe { CLIENTS[client_index].pid };
    let proc_index = match proc_by_native(native_pid) {
        Some(index) => index,
        None => {
            send_done(reply_cap, 1);
            let _ = rt::cap_revoke(reply_cap);
            return;
        }
    };
    let action = unsafe { PROCS[proc_index].actions[(signal - 1) as usize] };
    let default_action = if action.handler == 1 {
        0
    } else if action.handler == 0 {
        default_signal_action(signal)
    } else {
        0
    };
    let mut result = rt::Message::new(rt::MSG_POSIX_SIGNAL_ACTION_RESULT);
    result.words[0] = action.handler as u32;
    result.words[1] = (action.handler >> 32) as u32;
    result.words[2] = action.flags;
    result.words[3] = action.mask;
    result.words[4] = default_action;
    result.len = 5;
    send(reply_cap, &result);
    let _ = rt::cap_revoke(reply_cap);
}

fn handle_message(reply_endpoint: u32, message: &rt::Message, capability: u32) {
    let pid = message.words[12];
    let ppid = message.words[13];
    if message.tag == rt::MSG_POSIX_EXIT {
        cleanup_client(pid);
        revoke_proc_self(pid);
        if let Some(index) = proc_by_native(pid) {
            if unsafe { PROCS[index].handle == 0 } {
                unsafe {
                    PROCS[index] = EMPTY_PROC;
                }
            }
        }
        return;
    }
    if message.tag == rt::MSG_POSIX_BEGIN || message.tag == rt::MSG_POSIX_END {
        return;
    }
    if pid == 0 {
        send_done(reply_endpoint, 1);
        return;
    }
    let index = match activate_client(pid, ppid) {
        Some(index) => index,
        None => {
            send_done(reply_endpoint, 1);
            return;
        }
    };
    if message.tag == rt::MSG_POSIX_REGISTER {
        if capability == 0 {
            send_done(reply_endpoint, 1);
            return;
        }
        let old_reply = unsafe { CLIENTS[index].reply };
        if old_reply != 0 && old_reply != capability {
            let _ = rt::cap_revoke(old_reply);
        }
        unsafe {
            CLIENTS[index].reply = capability;
        }
        save_client(index);
        let mut reply = rt::Message::new(rt::MSG_POSIX_DONE);
        reply.words[0] = 0;
        reply.words[1] = if let Some(proc_index) = proc_by_native(pid) {
            unsafe { PROCS[proc_index].mask & 0x7fff_ffff }
        } else {
            0
        };
        reply.words[2] = unsafe { STDIO_FD[0] };
        reply.words[3] = unsafe { STDIO_FD[1] };
        reply.words[4] = unsafe { STDIO_FD[2] };
        reply.len = 5;
        send(capability, &reply);
        return;
    }
    let reply = unsafe {
        if CLIENTS[index].reply != 0 {
            CLIENTS[index].reply
        } else {
            reply_endpoint
        }
    };
    if message.tag == rt::MSG_POSIX_GETPID {
        handle_getpid(reply, index);
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_FORK_CHILD {
        handle_fork_child(reply, message, capability);
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_WAIT {
        handle_wait(reply, message);
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_SIGNAL_ACTION {
        handle_signal_action(capability, message, index);
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_REGISTER_PROCESS {
        if capability == 0 {
            send_done(reply, 1);
            return;
        }
        if let Some(proc_index) = proc_by_native(pid) {
            let old = unsafe { PROCS[proc_index].self_handle };
            if old != 0 && old != capability {
                let _ = rt::cap_revoke(old);
            }
            unsafe {
                PROCS[proc_index].self_handle = capability;
            }
            save_client(index);
            send_done(reply, 0);
            return;
        }
        send_done(reply, 1);
        return;
    }
    if message.tag == rt::MSG_POSIX_EXEC_RESET {
        handle_exec_reset(reply, index);
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_KILL {
        handle_kill(reply, message);
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_SIGACTION {
        handle_sigaction(reply, message, index);
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_SIGPROCMASK {
        handle_sigprocmask(reply, message, index);
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_DUP2 {
        handle_dup2(reply, message);
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_PATH_PART {
        let total = message.words[0] as usize;
        let offset = message.words[1] as usize;
        let chunk = message.words[2] as usize;
        if total > 0 && total <= MAX_APP_PATH && chunk > 0 && chunk <= 36 && offset + chunk <= total
        {
            if offset == 0 {
                unsafe {
                    STAGED_LEN = 0;
                    STAGED_TOTAL = total;
                }
            }
            let mut bytes = [0u8; 36];
            if unsafe { STAGED_TOTAL } == total
                && message_bytes(&message, 3, chunk, &mut bytes[..chunk])
            {
                let mut byte_index = 0usize;
                while byte_index < chunk {
                    unsafe {
                        STAGED_PATH[offset + byte_index] = bytes[byte_index];
                    }
                    byte_index += 1;
                }
                unsafe {
                    STAGED_LEN = offset + chunk;
                }
            }
        }
        save_client(index);
        return;
    }
    if message.tag == rt::MSG_POSIX_RENAME_PART {
        let which = message.words[0] as usize;
        let total = message.words[1] as usize;
        let offset = message.words[2] as usize;
        let chunk = message.words[3] as usize;
        if which < 2
            && total > 0
            && total <= MAX_APP_PATH
            && chunk > 0
            && chunk <= 32
            && offset + chunk <= total
        {
            if offset == 0 {
                unsafe {
                    RENAME_LEN[which] = 0;
                    RENAME_TOTAL[which] = total;
                }
            }
            let mut bytes = [0u8; 32];
            if unsafe { RENAME_TOTAL[which] } == total
                && message_bytes(&message, 4, chunk, &mut bytes[..chunk])
            {
                let mut byte_index = 0usize;
                while byte_index < chunk {
                    unsafe {
                        RENAME_PATH[which][offset + byte_index] = bytes[byte_index];
                    }
                    byte_index += 1;
                }
                unsafe {
                    RENAME_LEN[which] = offset + chunk;
                }
            }
        }
        save_client(index);
        return;
    }
    match message.tag {
        rt::MSG_POSIX_OPEN => handle_open(reply, message),
        rt::MSG_POSIX_PIPE => handle_pipe(reply),
        rt::MSG_POSIX_READ => handle_read(reply, message),
        rt::MSG_POSIX_WRITE => handle_write(reply, message),
        rt::MSG_POSIX_CLOSE => {
            let closed = close_app_fd(message.words[0]);
            send_done(reply, if closed { 0 } else { 1 });
        }
        rt::MSG_POSIX_CHDIR => handle_chdir(reply, message),
        rt::MSG_POSIX_GETCWD => handle_getcwd(reply),
        rt::MSG_POSIX_MKDIR => handle_mkdir(reply, message),
        rt::MSG_POSIX_UNLINK => handle_unlink(reply, message),
        rt::MSG_POSIX_RMDIR => handle_rmdir(reply, message),
        rt::MSG_POSIX_RENAME => handle_rename(reply),
        rt::MSG_POSIX_LIST => handle_list(reply, message),
        rt::MSG_POSIX_SOCKET => handle_socket(reply, message),
        rt::MSG_POSIX_CONNECT => handle_connect(reply, message),
        rt::MSG_POSIX_SEND => handle_send(reply, message),
        rt::MSG_POSIX_RECV => handle_recv(reply, message),
        rt::MSG_POSIX_BIND => handle_bind(reply, message),
        rt::MSG_POSIX_LISTEN => handle_listen(reply, message),
        rt::MSG_POSIX_ACCEPT => handle_accept(reply, message),
        rt::MSG_POSIX_POLL => handle_poll(reply, message),
        rt::MSG_POSIX_SOCKNAME => handle_name(reply, message),
        rt::MSG_POSIX_SHUTDOWN => handle_shutdown(reply, message),
        rt::MSG_POSIX_STAT => handle_stat(reply, message),
        rt::MSG_POSIX_FSTAT => handle_fstat(reply, message),
        rt::MSG_POSIX_LSEEK => handle_lseek(reply, message),
        rt::MSG_POSIX_DUP => handle_dup(reply, message),
        rt::MSG_POSIX_STDIO_RESET => handle_stdio_reset(reply, message),
        rt::MSG_POSIX_SENDTO => handle_sendto(reply, message),
        rt::MSG_POSIX_RECVFROM => handle_recvfrom(reply, message),
        _ => {}
    }
    save_client(index);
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
    unsafe {
        CWD[0] = b'/';
        CWD_LEN = 1;
    }
    let _ = rt::write(READY);
    unsafe {
        CONSOLE_OUT = rt::BOOTSTRAP_CAP6;
        CONSOLE_IN = rt::BOOTSTRAP_CAP7;
    }
    let net_request = rt::BOOTSTRAP_CAP4;
    let net_reply = rt::BOOTSTRAP_CAP5;
    if setup.message.words[0] != 0 && net_request != 0 && net_reply != 0 {
        let attach = rt::Message::new(rt::MSG_NET_ATTACH);
        if rt::endpoint_send_cap_blocking(net_request, &attach, setup.capability).is_ok() {
            if let Ok(reply) = rt::endpoint_recv_blocking(net_reply) {
                if reply.tag == rt::MSG_NET_REPLY && reply.words[0] == 0 {
                    unsafe {
                        NET_REQUEST = net_request;
                        NET_REPLY = net_reply;
                    }
                }
            }
        }
    }
    loop {
        if any_waiting() {
            match rt::endpoint_recv_cap(rt::BOOTSTRAP_CAP2) {
                Ok(received) => {
                    handle_message(rt::BOOTSTRAP_CAP3, &received.message, received.capability);
                }
                Err(rt::ERROR_WOULD_BLOCK) => {}
                Err(_) => fail(),
            }
            if any_waiting() {
                poll_children();
            }
        } else {
            let received = match rt::endpoint_recv_cap_blocking(rt::BOOTSTRAP_CAP2) {
                Ok(received) => received,
                Err(_) => fail(),
            };
            handle_message(rt::BOOTSTRAP_CAP3, &received.message, received.capability);
            if any_waiting() {
                poll_children();
            }
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}
