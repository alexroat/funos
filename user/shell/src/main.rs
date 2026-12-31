//! Minimal native capax text shell.
//!
//! The shell has four bootstrap capabilities: terminal/console output (cap0),
//! terminal/console input (cap1), an optional filesystem request endpoint
//! (cap2) and its reply endpoint (cap3). It line-edits input, runs built-ins,
//! spawns initrd images, and uses the filesystem service through capabilities
//! and a shared file buffer.

#![no_std]
#![no_main]
#![cfg_attr(feature = "auto-posix", allow(dead_code))]

use capax_runtime as rt;

static HELP: &[u8] = b"commands: help, echo <text>, ls [path], cat <path>, save <path> <text>, rm <path>, mkdir <path>, cd <path>, pwd, run <image>, exec <image>, posix, exit\n";
static UNKNOWN: &[u8] = b"unknown command\n";
static BAD_NAME: &[u8] = b"bad image name\n";
static EXEC_FAILED: &[u8] = b"exec failed\n";
static SPAWN_FAILED: &[u8] = b"spawn failed\n";
static WAIT_FAILED: &[u8] = b"wait failed\n";
static BAD_FILE: &[u8] = b"bad file name\n";
static NO_FS: &[u8] = b"no filesystem\n";
static FS_FAILED: &[u8] = b"filesystem error\n";

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

fn send_output(mut bytes: &[u8]) {
    while !bytes.is_empty() {
        let length = if bytes.len() > 52 { 52 } else { bytes.len() };
        let message = match rt::output_message(&bytes[..length]) {
            Some(message) => message,
            None => return,
        };
        loop {
            match rt::endpoint_send_blocking(rt::BOOTSTRAP_CAP0, &message) {
                Ok(()) => break,
                Err(rt::ERROR_WOULD_BLOCK) => continue,
                Err(_) => return,
            }
        }
        bytes = &bytes[length..];
    }
}

fn send_decimal(mut value: u32) {
    let mut buffer = [0u8; 10];
    let mut index = buffer.len();
    loop {
        index -= 1;
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    send_output(&buffer[index..]);
}

fn read_byte() -> u8 {
    loop {
        if let Ok(message) = rt::endpoint_recv_blocking(rt::BOOTSTRAP_CAP1) {
            if let Some(byte) = rt::input_byte(&message) {
                return byte;
            }
        }
    }
}

fn wait_for_exit(handle: u32) -> u32 {
    loop {
        match rt::wait_blocking(handle) {
            Ok(code) => return code,
            Err(rt::ERROR_WOULD_BLOCK) => continue,
            Err(_) => return 0xffff_ffff,
        }
    }
}

fn run_image(name: &[u8], posix_request: u32, posix_reply: u32) {
    if name.is_empty() || name.len() > 16 {
        send_output(BAD_NAME);
        return;
    }
    let handle = match rt::spawn(
        name,
        rt::BOOTSTRAP_CAP0,
        rt::BOOTSTRAP_CAP1,
        posix_request,
        posix_reply,
    ) {
        Ok(handle) => handle,
        Err(_) => {
            send_output(SPAWN_FAILED);
            return;
        }
    };
    let status = wait_for_exit(handle);
    if status == 0xffff_ffff {
        send_output(WAIT_FAILED);
    } else {
        send_output(b"exit ");
        send_decimal(status);
        send_output(b"\n");
    }
    let _ = rt::cap_revoke(handle);
}

fn get_name(message: &rt::Message, buffer: &mut [u8; 52]) -> usize {
    let length = message.words[0] as usize;
    let mut index = 0usize;
    while index < length && index < 52 {
        buffer[index] = ((message.words[1 + index / 4] >> ((index % 4) * 8)) & 0xff) as u8;
        index += 1;
    }
    if length > 52 {
        0
    } else {
        length
    }
}

fn shared_write(address: u64, offset: usize, value: u8) {
    // SAFETY: the filesystem attached this shared page to the shell.
    unsafe {
        (address as *mut u8).add(offset).write_volatile(value);
    }
}

fn shared_read(address: u64, offset: usize) -> u8 {
    // SAFETY: same shared-page contract as shared_write.
    unsafe { (address as *const u8).add(offset).read_volatile() }
}

fn send_fs(fs_request: u32, message: &rt::Message) -> bool {
    rt::endpoint_send_blocking(fs_request, message).is_ok()
}

fn recv_fs(fs_reply: u32) -> Option<rt::Message> {
    rt::endpoint_recv_blocking(fs_reply).ok()
}

fn wait_fs_done(fs_reply: u32) -> bool {
    match recv_fs(fs_reply) {
        Some(reply) if reply.tag == rt::MSG_FS_DONE => reply.words[0] == 0,
        _ => false,
    }
}

fn put_path(shared: u64, path: &[u8]) -> bool {
    if path.is_empty() || path.len() > 128 {
        return false;
    }
    let mut index = 0usize;
    while index < path.len() {
        shared_write(shared, rt::FS_PATH_OFFSET + index, path[index]);
        index += 1;
    }
    true
}

fn fs_path_message(fs_request: u32, tag: u32, shared: u64, path: &[u8], data_len: usize) -> bool {
    if !put_path(shared, path) {
        return false;
    }
    let mut message = rt::Message::new(tag);
    message.words[0] = path.len() as u32;
    message.words[1] = data_len as u32;
    send_fs(fs_request, &message)
}

fn fs_open(fs_request: u32, fs_reply: u32, shared: u64, path: &[u8], flags: u32) -> Option<u32> {
    if !put_path(shared, path) {
        return None;
    }
    let mut message = rt::Message::new(rt::MSG_FS_OPEN);
    message.words[0] = path.len() as u32;
    message.words[1] = flags;
    if !send_fs(fs_request, &message) {
        return None;
    }
    match recv_fs(fs_reply) {
        Some(reply) if reply.tag == rt::MSG_FS_FD && reply.words[0] == 0 => Some(reply.words[1]),
        _ => None,
    }
}

fn fs_close(fs_request: u32, fs_reply: u32, fd: u32) -> bool {
    let mut message = rt::Message::new(rt::MSG_FS_CLOSE);
    message.words[0] = fd;
    if !send_fs(fs_request, &message) {
        return false;
    }
    wait_fs_done(fs_reply)
}

fn fs_write_fd(fs_request: u32, fs_reply: u32, fd: u32, length: usize) -> bool {
    let mut message = rt::Message::new(rt::MSG_FS_WRITE_FD);
    message.words[0] = fd;
    message.words[1] = length as u32;
    if !send_fs(fs_request, &message) {
        return false;
    }
    wait_fs_done(fs_reply)
}

fn fs_list_path(fs_request: u32, fs_reply: u32, shared: u64, path: &[u8]) -> bool {
    if !fs_path_message(fs_request, rt::MSG_FS_LIST_PATH, shared, path, 0) {
        return false;
    }
    let mut long_name = [0u8; 255];
    loop {
        match recv_fs(fs_reply) {
            Some(reply) if reply.tag == rt::MSG_FS_NAME => {
                let mut name = [0u8; 52];
                let length = get_name(&reply, &mut name);
                if length > 0 {
                    send_output(&name[..length]);
                    send_output(b"\n");
                }
            }
            Some(reply) if reply.tag == rt::MSG_FS_NAME_PART => {
                let total = reply.words[0] as usize;
                let offset = reply.words[1] as usize;
                let chunk = reply.words[2] as usize;
                if total == 0 || total > long_name.len() || chunk == 0 || chunk > 44 ||
                    offset + chunk > total {
                    continue;
                }
                let mut index = 0usize;
                while index < chunk {
                    long_name[offset + index] =
                        ((reply.words[3 + index / 4] >> ((index % 4) * 8)) & 0xff) as u8;
                    index += 1;
                }
                if offset + chunk == total {
                    send_output(&long_name[..total]);
                    send_output(b"\n");
                }
            }
            Some(reply) if reply.tag == rt::MSG_FS_DONE => return reply.words[0] == 0,
            _ => return false,
        }
    }
}

fn fs_cat_path(fs_request: u32, fs_reply: u32, shared: u64, path: &[u8]) -> bool {
    let fd = match fs_open(fs_request, fs_reply, shared, path, rt::O_RDONLY) {
        Some(fd) => fd,
        None => return false,
    };
    let mut eof = false;
    let mut ok = true;
    while !eof {
        let mut message = rt::Message::new(rt::MSG_FS_READ_FD);
        message.words[0] = fd;
        message.words[1] = 512;
        if !send_fs(fs_request, &message) {
            ok = false;
            break;
        }
        let mut data_received = false;
        loop {
            match recv_fs(fs_reply) {
                Some(reply) if reply.tag == rt::MSG_FS_DATA => {
                    data_received = true;
                    let length = if reply.words[0] as usize > 512 {
                        512
                    } else {
                        reply.words[0] as usize
                    };
                    let mut chunk = [0u8; 52];
                    let mut offset = 0usize;
                    while offset < length {
                        let mut count = length - offset;
                        if count > chunk.len() {
                            count = chunk.len();
                        }
                        let mut index = 0usize;
                        while index < count {
                            chunk[index] = shared_read(shared, offset + index);
                            index += 1;
                        }
                        send_output(&chunk[..count]);
                        offset += count;
                    }
                    if length == 0 {
                        eof = true;
                    }
                }
                Some(reply) if reply.tag == rt::MSG_FS_DONE => {
                    if reply.words[0] != 0 {
                        ok = false;
                    }
                    if !data_received {
                        eof = true;
                    }
                    break;
                }
                _ => {
                    ok = false;
                    eof = true;
                    break;
                }
            }
        }
        if !ok {
            break;
        }
    }
    let closed = fs_close(fs_request, fs_reply, fd);
    ok && closed
}

fn fs_save_path(fs_request: u32, fs_reply: u32, shared: u64, path: &[u8], text: &[u8]) -> bool {
    let length = text.len() + 1;
    if length > 512 {
        return false;
    }
    let fd = match fs_open(
        fs_request,
        fs_reply,
        shared,
        path,
        rt::O_WRONLY | rt::O_CREAT | rt::O_TRUNC,
    ) {
        Some(fd) => fd,
        None => return false,
    };
    let mut index = 0usize;
    while index < text.len() {
        shared_write(shared, index, text[index]);
        index += 1;
    }
    shared_write(shared, text.len(), b'\n');
    let written = fs_write_fd(fs_request, fs_reply, fd, length);
    let closed = fs_close(fs_request, fs_reply, fd);
    written && closed
}

fn fs_remove_path(fs_request: u32, fs_reply: u32, shared: u64, path: &[u8]) -> bool {
    fs_path_message(fs_request, rt::MSG_FS_REMOVE_PATH, shared, path, 0) && wait_fs_done(fs_reply)
}

fn fs_mkdir_path(fs_request: u32, fs_reply: u32, shared: u64, path: &[u8]) -> bool {
    fs_path_message(fs_request, rt::MSG_FS_MKDIR, shared, path, 0) && wait_fs_done(fs_reply)
}

fn fs_cd_path(fs_request: u32, fs_reply: u32, shared: u64, path: &[u8]) -> bool {
    fs_path_message(fs_request, rt::MSG_FS_CHDIR, shared, path, 0) && wait_fs_done(fs_reply)
}

fn fs_pwd(fs_request: u32, fs_reply: u32, shared: u64) -> bool {
    let message = rt::Message::new(rt::MSG_FS_GETCWD);
    if !send_fs(fs_request, &message) {
        return false;
    }
    loop {
        match recv_fs(fs_reply) {
            Some(reply) if reply.tag == rt::MSG_FS_DATA => {
                let length = if reply.words[0] as usize > 255 {
                    255
                } else {
                    reply.words[0] as usize
                };
                let mut index = 0usize;
                let mut line = [0u8; 64];
                while index < length {
                    let count = if length - index > line.len() {
                        line.len()
                    } else {
                        length - index
                    };
                    let mut byte = 0usize;
                    while byte < count {
                        line[byte] = shared_read(shared, index + byte);
                        byte += 1;
                    }
                    send_output(&line[..count]);
                    index += count;
                }
                send_output(b"\n");
            }
            Some(reply) if reply.tag == rt::MSG_FS_DONE => return reply.words[0] == 0,
            _ => return false,
        }
    }
}

fn split_save(arguments: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut split = 0usize;
    while split < arguments.len() && arguments[split] != b' ' {
        split += 1;
    }
    let name = &arguments[..split];
    if name.is_empty() || name.len() > 128 {
        return None;
    }
    let mut text_start = split;
    while text_start < arguments.len() && arguments[text_start] == b' ' {
        text_start += 1;
    }
    Some((name, &arguments[text_start..]))
}

fn execute(
    line: &[u8],
    fs_request: u32,
    fs_reply: u32,
    shared: u64,
    posix_request: u32,
    posix_reply: u32,
) {
    let mut start = 0usize;
    while start < line.len() && line[start] == b' ' {
        start += 1;
    }
    let mut end = line.len();
    while end > start && line[end - 1] == b' ' {
        end -= 1;
    }
    let line = &line[start..end];
    if line.is_empty() {
        return;
    }
    if line == b"help" {
        send_output(HELP);
    } else if line == b"posix" {
        run_image(b"sh", posix_request, posix_reply);
    } else if let Some(text) = line.strip_prefix(b"echo ") {
        send_output(text);
        send_output(b"\n");
    } else if let Some(name) = line.strip_prefix(b"run ") {
        run_image(name, posix_request, posix_reply);
    } else if let Some(name) = line.strip_prefix(b"exec ") {
        if name.is_empty() || name.len() > 16 {
            send_output(BAD_NAME);
        } else if rt::exec(name).is_err() {
            send_output(EXEC_FAILED);
        }
    } else if line == b"ls" || line.starts_with(b"ls ") {
        let path: &[u8] = if line.len() == 2 { b"." } else { &line[3..] };
        if fs_request == 0 || fs_reply == 0 || shared == 0 {
            send_output(NO_FS);
        } else if path.is_empty() || path.len() > 128 {
            send_output(BAD_FILE);
        } else if !fs_list_path(fs_request, fs_reply, shared, path) {
            send_output(FS_FAILED);
        }
    } else if let Some(path) = line.strip_prefix(b"cat ") {
        if fs_request == 0 || fs_reply == 0 || shared == 0 {
            send_output(NO_FS);
        } else if path.is_empty() || path.len() > 128 {
            send_output(BAD_FILE);
        } else if !fs_cat_path(fs_request, fs_reply, shared, path) {
            send_output(FS_FAILED);
        }
    } else if let Some(arguments) = line.strip_prefix(b"save ") {
        if fs_request == 0 || fs_reply == 0 || shared == 0 {
            send_output(NO_FS);
        } else if let Some((path, text)) = split_save(arguments) {
            if fs_save_path(fs_request, fs_reply, shared, path, text) {
                send_output(b"saved\n");
            } else {
                send_output(FS_FAILED);
            }
        } else {
            send_output(BAD_FILE);
        }
    } else if let Some(path) = line.strip_prefix(b"rm ") {
        if fs_request == 0 || fs_reply == 0 || shared == 0 {
            send_output(NO_FS);
        } else if path.is_empty() || path.len() > 128 {
            send_output(BAD_FILE);
        } else if fs_remove_path(fs_request, fs_reply, shared, path) {
            send_output(b"removed\n");
        } else {
            send_output(FS_FAILED);
        }
    } else if let Some(path) = line.strip_prefix(b"mkdir ") {
        if fs_request == 0 || fs_reply == 0 || shared == 0 {
            send_output(NO_FS);
        } else if path.is_empty() || path.len() > 128 {
            send_output(BAD_FILE);
        } else if fs_mkdir_path(fs_request, fs_reply, shared, path) {
            send_output(b"mkdir ok\n");
        } else {
            send_output(FS_FAILED);
        }
    } else if let Some(path) = line.strip_prefix(b"cd ") {
        if fs_request == 0 || fs_reply == 0 || shared == 0 {
            send_output(NO_FS);
        } else if path.is_empty() || path.len() > 128 {
            send_output(BAD_FILE);
        } else if fs_cd_path(fs_request, fs_reply, shared, path) {
            send_output(b"cd ok\n");
        } else {
            send_output(FS_FAILED);
        }
    } else if line == b"pwd" {
        if fs_request == 0 || fs_reply == 0 || shared == 0 {
            send_output(NO_FS);
        } else if !fs_pwd(fs_request, fs_reply, shared) {
            send_output(FS_FAILED);
        }
    } else if line == b"exit" {
        send_output(b"capax-shell: bye\n");
        rt::exit(42);
    } else {
        send_output(UNKNOWN);
    }
}

fn start_posix(
    fs_request: u32,
    fs_reply: u32,
    shared_cap: u32,
    net_request: u32,
    net_reply: u32,
) -> (u32, u32) {
    if fs_request == 0 || fs_reply == 0 || shared_cap == 0 {
        return (0, 0);
    }
    let posix_request = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => return (0, 0),
    };
    let posix_reply = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => return (0, 0),
    };
    let has_net = net_request != 0 && net_reply != 0;
    let net_placeholder_request = if has_net { net_request } else { fs_request };
    let net_placeholder_reply = if has_net { net_reply } else { fs_reply };
    if rt::spawn_caps(
        b"posix",
        &[
            fs_request,
            fs_reply,
            posix_request,
            posix_reply,
            net_placeholder_request,
            net_placeholder_reply,
            rt::BOOTSTRAP_CAP0,
            rt::BOOTSTRAP_CAP1,
        ],
    )
    .is_err()
    {
        return (0, 0);
    }
    let mut setup = rt::Message::new(rt::MSG_POSIX_SETUP);
    setup.words[0] = if has_net { 1 } else { 0 };
    if rt::endpoint_send_cap_blocking(posix_request, &setup, shared_cap).is_err() {
        return (0, 0);
    }
    match rt::endpoint_recv_blocking(posix_reply) {
        Ok(message) if message.tag == rt::MSG_POSIX_READY => (posix_request, posix_reply),
        _ => (0, 0),
    }
}

fn attach_filesystem() -> (u32, u32, u64, u32) {
    match rt::cap_dup(rt::BOOTSTRAP_CAP2, rt::RIGHTS_SEND) {
        Ok(duplicate) => {
            let _ = rt::cap_revoke(duplicate);
        }
        Err(_) => return (0, 0, 0, 0),
    }
    match rt::cap_dup(rt::BOOTSTRAP_CAP3, rt::RIGHTS_RECV) {
        Ok(duplicate) => {
            let _ = rt::cap_revoke(duplicate);
        }
        Err(_) => return (0, 0, 0, 0),
    }
    let filesystem_request = rt::BOOTSTRAP_CAP2;
    let filesystem_reply = rt::BOOTSTRAP_CAP3;
    match rt::endpoint_recv_cap_blocking(filesystem_reply) {
        Ok(received) if received.message.tag == rt::MSG_FS_ATTACH => {
            match rt::shared_map(received.capability) {
                Ok(address) => (
                    filesystem_request,
                    filesystem_reply,
                    address,
                    received.capability,
                ),
                Err(_) => (filesystem_request, filesystem_reply, 0, 0),
            }
        }
        _ => (filesystem_request, filesystem_reply, 0, 0),
    }
}

fn native_shell(
    filesystem_request: u32,
    filesystem_reply: u32,
    shared: u64,
    posix_request: u32,
    posix_reply: u32,
) -> ! {
    send_output(b"capax-shell: ready\n");
    let mut line = [0u8; 127];
    let mut length = 0usize;
    let mut swallow_lf = false;
    loop {
        send_output(b"capax> ");
        loop {
            let byte = read_byte();
            if swallow_lf {
                swallow_lf = false;
                if byte == b'\n' {
                    continue;
                }
            }
            match byte {
                b'\r' | b'\n' => {
                    swallow_lf = byte == b'\r';
                    send_output(b"\n");
                    execute(
                        &line[..length],
                        filesystem_request,
                        filesystem_reply,
                        shared,
                        posix_request,
                        posix_reply,
                    );
                    length = 0;
                    break;
                }
                b'\x08' | b'\x7f' => {
                    if length > 0 {
                        length -= 1;
                        send_output(b"\x08 \x08");
                    }
                }
                0x20..=0x7e => {
                    if length < line.len() {
                        line[length] = byte;
                        length += 1;
                        send_output(&[byte]);
                    }
                }
                _ => {}
            }
        }
    }
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let (filesystem_request, filesystem_reply, shared, shared_cap) = attach_filesystem();
    let net_request = match rt::cap_dup(rt::BOOTSTRAP_CAP4, rt::RIGHTS_SEND) {
        Ok(duplicate) => {
            let _ = rt::cap_revoke(duplicate);
            rt::BOOTSTRAP_CAP4
        }
        Err(_) => 0,
    };
    let net_reply = match rt::cap_dup(rt::BOOTSTRAP_CAP5, rt::RIGHTS_RECV) {
        Ok(duplicate) => {
            let _ = rt::cap_revoke(duplicate);
            rt::BOOTSTRAP_CAP5
        }
        Err(_) => 0,
    };
    let (posix_request, posix_reply) =
        start_posix(filesystem_request, filesystem_reply, shared_cap, net_request, net_reply);
    #[cfg(feature = "auto-posix")]
    {
        if posix_request != 0 && posix_reply != 0 {
            run_image(b"sh", posix_request, posix_reply);
            rt::exit(0);
        }
        native_shell(
            filesystem_request,
            filesystem_reply,
            shared,
            posix_request,
            posix_reply,
        )
    }
    #[cfg(not(feature = "auto-posix"))]
    {
        native_shell(
            filesystem_request,
            filesystem_reply,
            shared,
            posix_request,
            posix_reply,
        )
    }
}
