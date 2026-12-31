//! Minimal native user runtime for capax M3 user images.
//!
//! It wraps the native syscall ABI (arm64 `svc #0`, x86_64 `int 0x80`), the
//! fixed 64-byte message format, and the M3 bootstrap capability slots. This is
//! not a POSIX or libc layer.

#![no_std]

pub const SYSCALL_WRITE: u64 = 1;
pub const SYSCALL_EXIT: u64 = 2;
pub const SYSCALL_ENDPOINT_CREATE: u64 = 0x10;
pub const SYSCALL_CAP_DUP: u64 = 0x11;
pub const SYSCALL_CAP_REVOKE: u64 = 0x12;
pub const SYSCALL_ENDPOINT_SEND: u64 = 0x13;
pub const SYSCALL_ENDPOINT_RECV: u64 = 0x14;
pub const SYSCALL_SPAWN: u64 = 0x15;
pub const SYSCALL_SPAWN_CAPS: u64 = 0x29;
pub const SYSCALL_FORK: u64 = 0x2a;
pub const SYSCALL_GETPID: u64 = 0x2b;
pub const SYSCALL_PROCESS_PID: u64 = 0x2c;
pub const SYSCALL_GETPPID: u64 = 0x2d;
pub const SYSCALL_CLOCK: u64 = 0x2e;
pub const SYSCALL_SLEEP_UNTIL: u64 = 0x2f;
pub const SYSCALL_COUNTER: u64 = 0x30;
pub const SYSCALL_COUNTER_FREQ: u64 = 0x31;
pub const SYSCALL_UPCALL_ARM: u64 = 0x32;
pub const SYSCALL_UPCALL_SIGNAL: u64 = 0x33;
pub const SYSCALL_UPCALL_RETURN: u64 = 0x34;
pub const SYSCALL_PROCESS_SELF: u64 = 0x35;
pub const SYSCALL_THREAD_CREATE: u64 = 0x36;
pub const SYSCALL_THREAD_EXIT: u64 = 0x37;
pub const SYSCALL_THREAD_TLS_SET: u64 = 0x38;
pub const SYSCALL_THREAD_TLS_GET: u64 = 0x39;
pub const SYSCALL_ANON_MAP: u64 = 0x3a;
pub const SYSCALL_ANON_UNMAP: u64 = 0x3b;
pub const SYSCALL_ANON_PROTECT: u64 = 0x3c;
pub const SYSCALL_WAIT: u64 = 0x16;
pub const SYSCALL_CONSOLE_READ: u64 = 0x17;
pub const SYSCALL_EXEC: u64 = 0x18;
pub const SYSCALL_SHARED_CREATE: u64 = 0x19;
pub const SYSCALL_SHARED_MAP: u64 = 0x1a;
pub const SYSCALL_ENDPOINT_SEND_CAP: u64 = 0x1b;
pub const SYSCALL_ENDPOINT_RECV_CAP: u64 = 0x1c;
pub const SYSCALL_DEVICE_COUNT: u64 = 0x1d;
pub const SYSCALL_DEVICE_CLAIM: u64 = 0x1e;
pub const SYSCALL_DEVICE_MAP: u64 = 0x1f;
pub const SYSCALL_DMA_CREATE: u64 = 0x23;
pub const SYSCALL_DMA_MAP: u64 = 0x24;
pub const SYSCALL_DMA_PHYS: u64 = 0x25;
pub const DMA_FLAG_SURFACE: u32 = 1;
pub const DEVICE_KIND_UNKNOWN: u32 = 0;
pub const DEVICE_KIND_VIRTIO_MMIO: u32 = 1;
pub const DEVICE_KIND_VIRTIO_PCI: u32 = 2;
pub const SYSCALL_DEVICE_IRQ_WAIT: u64 = 0x26;
pub const SYSCALL_DEVICE_IRQ_ACK: u64 = 0x27;
pub const SYSCALL_DEVICE_INFO: u64 = 0x28;
pub const SYSCALL_NOTIFICATION_CREATE: u64 = 0x20;
pub const SYSCALL_NOTIFICATION_SIGNAL: u64 = 0x21;
pub const SYSCALL_NOTIFICATION_WAIT: u64 = 0x22;

/// Syscall flag: block the current thread while the operation would fail.
pub const FLAG_BLOCK: u64 = 1;

/// Error wire values used by polling loops.
pub const ERROR_INVALID_ARGUMENT: i64 = -1;
pub const ERROR_INVALID_ADDRESS: i64 = -5;
pub const ERROR_WOULD_BLOCK: i64 = -8;
pub const ERROR_NOT_SUPPORTED: i64 = -10;

pub const RIGHTS_READ: u32 = 1 << 0;
pub const RIGHTS_WRITE: u32 = 1 << 1;
pub const RIGHTS_EXEC: u32 = 1 << 2;
pub const RIGHTS_MAP: u32 = 1 << 3;
pub const RIGHTS_SEND: u32 = 1 << 4;
pub const RIGHTS_RECV: u32 = 1 << 5;
pub const RIGHTS_WAIT: u32 = 1 << 6;
pub const RIGHTS_SIGNAL: u32 = 1 << 7;
pub const RIGHTS_DUPLICATE: u32 = 1 << 8;
pub const RIGHTS_TRANSFER: u32 = 1 << 9;
pub const RIGHTS_MANAGE: u32 = 1 << 10;

/// Spawn with two initial capabilities places them at slots 1 and 2. A freshly
/// spawned process has generation 1 in each slot, giving these fixed handles.
pub const BOOTSTRAP_CAP0: u32 = 0x8001;
pub const BOOTSTRAP_CAP1: u32 = 0x8002;
pub const BOOTSTRAP_CAP2: u32 = 0x8003;
pub const BOOTSTRAP_CAP3: u32 = 0x8004;
pub const BOOTSTRAP_CAP4: u32 = 0x8005;
pub const BOOTSTRAP_CAP5: u32 = 0x8006;
pub const BOOTSTRAP_CAP6: u32 = 0x8007;
pub const BOOTSTRAP_CAP7: u32 = 0x8008;

pub const SHARED_TEST_MAGIC: u64 = 0x5348_4d31;

pub const MSG_OUTPUT: u32 = 1;
pub const MSG_INPUT: u32 = 2;
pub const MSG_INPUT_EVENT: u32 = 3;
pub const MSG_DISPLAY_SURFACE: u32 = 4;
pub const MSG_DISPLAY_DAMAGE_ENDPOINT: u32 = 5;
pub const MSG_DISPLAY_DAMAGE: u32 = 6;
pub const MSG_DEVICE_MANAGER_DIRECTORY: u32 = 7;
pub const MSG_DEVICE_MANAGER_COUNT: u32 = 8;
pub const MSG_DEVICE_MANAGER_DEVICE: u32 = 9;
pub const MSG_BLOCK_ATTACH: u32 = 10;
pub const MSG_BLOCK_ATTACHED: u32 = 11;
pub const MSG_BLOCK_READ: u32 = 12;
pub const MSG_BLOCK_WRITE: u32 = 13;
pub const MSG_BLOCK_DONE: u32 = 14;
pub const MSG_FS_ATTACH: u32 = 20;
pub const MSG_FS_LIST: u32 = 21;
pub const MSG_FS_NAME: u32 = 22;
pub const MSG_FS_READ: u32 = 23;
pub const MSG_FS_DATA: u32 = 24;
pub const MSG_FS_DONE: u32 = 25;
pub const MSG_FS_SAVE: u32 = 26;
pub const MSG_FS_REMOVE: u32 = 27;
pub const MSG_FS_MKDIR: u32 = 28;
pub const MSG_FS_LIST_PATH: u32 = 29;
pub const MSG_FS_READ_PATH: u32 = 30;
pub const MSG_FS_SAVE_PATH: u32 = 31;
pub const MSG_FS_REMOVE_PATH: u32 = 32;
pub const MSG_FS_CHDIR: u32 = 33;
pub const MSG_FS_GETCWD: u32 = 34;
pub const FS_PATH_OFFSET: usize = 2048;
/// Second path slot used by two-path FS requests such as rename.
pub const FS_PATH2_OFFSET: usize = FS_PATH_OFFSET + 256;
pub const MSG_FS_OPEN: u32 = 35;
pub const MSG_FS_FD: u32 = 36;
pub const MSG_FS_CLOSE: u32 = 37;
pub const MSG_FS_READ_FD: u32 = 38;
pub const MSG_FS_WRITE_FD: u32 = 39;
pub const O_RDONLY: u32 = 0;
pub const O_WRONLY: u32 = 1;
pub const O_RDWR: u32 = 2;
pub const O_ACCMODE: u32 = 3;
pub const O_CREAT: u32 = 0x40;
pub const O_TRUNC: u32 = 0x200;
pub const MSG_POSIX_SETUP: u32 = 50;
pub const MSG_POSIX_READY: u32 = 51;
pub const MSG_POSIX_BEGIN: u32 = 52;
pub const MSG_POSIX_END: u32 = 53;
pub const MSG_POSIX_OPEN: u32 = 54;
pub const MSG_POSIX_FD: u32 = 55;
pub const MSG_POSIX_READ: u32 = 56;
pub const MSG_POSIX_DATA: u32 = 57;
pub const MSG_POSIX_WRITE: u32 = 58;
pub const MSG_POSIX_CLOSE: u32 = 59;
pub const MSG_POSIX_DONE: u32 = 60;
pub const MSG_POSIX_CHDIR: u32 = 61;
pub const MSG_POSIX_GETCWD: u32 = 62;
pub const MSG_POSIX_MKDIR: u32 = 63;
pub const MSG_POSIX_UNLINK: u32 = 64;
pub const MSG_POSIX_RMDIR: u32 = 65;
pub const MSG_FS_STAT_PATH: u32 = 40;
pub const MSG_FS_STAT: u32 = 41;
pub const MSG_FS_NAME_PART: u32 = 42;
pub const MSG_FS_STAT_FD: u32 = 43;
pub const MSG_FS_SEEK: u32 = 44;
pub const MSG_FS_RENAME: u32 = 45;
pub const MSG_POSIX_LIST: u32 = 66;
pub const MSG_POSIX_NAME: u32 = 67;
pub const MSG_POSIX_EXIT: u32 = 68;
pub const MSG_POSIX_REGISTER: u32 = 69;
pub const MSG_POSIX_NAME_PART: u32 = 72;
pub const MSG_POSIX_PATH_PART: u32 = 73;
pub const MSG_POSIX_DATA_PART: u32 = 74;
pub const MSG_NET_ATTACH: u32 = 80;
pub const MSG_NET_SOCKET: u32 = 81;
pub const MSG_NET_CONNECT: u32 = 82;
pub const MSG_NET_BIND: u32 = 83;
pub const MSG_NET_SEND: u32 = 84;
pub const MSG_NET_RECV: u32 = 85;
pub const MSG_NET_CLOSE: u32 = 86;
pub const MSG_NET_REPLY: u32 = 87;
pub const MSG_NET_SENDTO: u32 = 88;
pub const MSG_NET_LISTEN: u32 = 89;
pub const MSG_NET_ACCEPT: u32 = 90;
pub const MSG_NET_POLL: u32 = 91;
pub const MSG_NET_NAME: u32 = 92;
pub const MSG_NET_SHUTDOWN: u32 = 93;
/// Internal wake message for a service-internal helper thread.
pub const MSG_NET_TICK: u32 = 94;
pub const MSG_POSIX_SOCKET: u32 = 90;
pub const MSG_POSIX_CONNECT: u32 = 91;
pub const MSG_POSIX_SEND: u32 = 92;
pub const MSG_POSIX_RECV: u32 = 93;
pub const MSG_POSIX_BIND: u32 = 94;
pub const MSG_POSIX_SENDTO: u32 = 95;
pub const MSG_POSIX_RECVFROM: u32 = 96;
pub const MSG_POSIX_DATA_FROM: u32 = 97;
pub const MSG_POSIX_EXEC_RESET: u32 = 114;
pub const MSG_POSIX_LISTEN: u32 = 115;
pub const MSG_POSIX_ACCEPT: u32 = 116;
pub const MSG_POSIX_POLL: u32 = 117;
pub const MSG_POSIX_SOCKNAME: u32 = 118;
pub const MSG_POSIX_SHUTDOWN: u32 = 119;
pub const MSG_POSIX_STAT: u32 = 120;
pub const MSG_POSIX_FSTAT: u32 = 121;
pub const MSG_POSIX_DUP: u32 = 123;
pub const MSG_POSIX_STAT_RESULT: u32 = 122;
pub const MSG_POSIX_LSEEK: u32 = 124;
pub const MSG_POSIX_RENAME: u32 = 125;
pub const MSG_POSIX_RENAME_PART: u32 = 126;
pub const MSG_POSIX_STDIO_RESET: u32 = 127;
pub const MSG_POSIX_GETPID: u32 = 98;
pub const MSG_POSIX_PID: u32 = 99;
pub const MSG_POSIX_FORK_CHILD: u32 = 100;
pub const MSG_POSIX_WAIT: u32 = 101;
pub const MSG_POSIX_WAIT_RESULT: u32 = 102;
pub const MSG_POSIX_REGISTER_PROCESS: u32 = 103;
pub const MSG_POSIX_KILL: u32 = 104;
pub const MSG_POSIX_SIGACTION: u32 = 105;
pub const MSG_POSIX_SIGACTION_RESULT: u32 = 106;
pub const MSG_POSIX_SIGPROCMASK: u32 = 107;
pub const MSG_POSIX_SIGMASK_RESULT: u32 = 108;
pub const MSG_POSIX_SIGNAL_ACTION: u32 = 109;
pub const MSG_POSIX_SIGNAL_ACTION_RESULT: u32 = 110;
pub const MSG_POSIX_DUP2: u32 = 111;
pub const MSG_POSIX_PIPE: u32 = 112;
pub const MSG_POSIX_PIPE_RESULT: u32 = 113;

pub type SysResult<T> = Result<T, i64>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Message {
    pub tag: u32,
    pub len: u32,
    pub words: [u32; 14],
}

impl Message {
    pub const fn new(tag: u32) -> Message {
        Message {
            tag,
            len: 0,
            words: [0; 14],
        }
    }
}

impl Default for Message {
    fn default() -> Message {
        Message::new(0)
    }
}

/// Build an output message. The first word is the byte length; up to 13 words
/// (52 bytes) of payload follow. Returns None if the chunk is too large.
pub fn output_message(bytes: &[u8]) -> Option<Message> {
    if bytes.len() > 52 {
        return None;
    }
    let mut message = Message::new(MSG_OUTPUT);
    message.words[0] = bytes.len() as u32;
    message.len = 1 + ((bytes.len() + 3) / 4) as u32;
    let mut index = 0usize;
    while index < bytes.len() {
        let word = 1 + index / 4;
        message.words[word] |= (bytes[index] as u32) << ((index % 4) * 8);
        index += 1;
    }
    Some(message)
}

/// Decode the payload of an output message.
pub fn output_bytes(message: &Message, out: &mut [u8]) -> usize {
    if message.tag != MSG_OUTPUT || message.len < 1 || message.len > 14 {
        return 0;
    }
    let declared = message.words[0] as usize;
    let available = ((message.len as usize) - 1) * 4;
    let mut count = declared;
    if count > available {
        count = available;
    }
    if count > out.len() {
        count = out.len();
    }
    let mut index = 0usize;
    while index < count {
        let word = 1 + index / 4;
        out[index] = ((message.words[word] >> ((index % 4) * 8)) & 0xff) as u8;
        index += 1;
    }
    count
}

pub fn input_message(byte: u8) -> Message {
    let mut message = Message::new(MSG_INPUT);
    message.len = 1;
    message.words[0] = byte as u32;
    message
}

pub fn input_byte(message: &Message) -> Option<u8> {
    if message.tag == MSG_INPUT && message.len >= 1 {
        Some((message.words[0] & 0xff) as u8)
    } else {
        None
    }
}

/// Build the display surface announcement carrying width/height words.
pub fn display_surface_message(width: u32, height: u32) -> Message {
    let mut message = Message::new(MSG_DISPLAY_SURFACE);
    message.len = 2;
    message.words[0] = width;
    message.words[1] = height;
    message
}

/// Decode a display surface announcement.
pub fn display_surface(message: &Message) -> Option<(u32, u32)> {
    if message.tag == MSG_DISPLAY_SURFACE && message.len >= 2 {
        Some((message.words[0], message.words[1]))
    } else {
        None
    }
}

/// Build a display damage/commit message for a surface rectangle.
pub fn display_damage_message(x: u32, y: u32, width: u32, height: u32) -> Message {
    let mut message = Message::new(MSG_DISPLAY_DAMAGE);
    message.len = 4;
    message.words[0] = x;
    message.words[1] = y;
    message.words[2] = width;
    message.words[3] = height;
    message
}

/// Decode a display damage/commit rectangle.
pub fn display_damage(message: &Message) -> Option<(u32, u32, u32, u32)> {
    if message.tag == MSG_DISPLAY_DAMAGE && message.len >= 4 {
        Some((
            message.words[0],
            message.words[1],
            message.words[2],
            message.words[3],
        ))
    } else {
        None
    }
}

/// Build a raw input event message: virtio-input type/code/value words.
pub fn input_event_message(kind: u16, code: u16, value: u32) -> Message {
    let mut message = Message::new(MSG_INPUT_EVENT);
    message.len = 3;
    message.words[0] = kind as u32;
    message.words[1] = code as u32;
    message.words[2] = value;
    message
}

/// Decode a raw input event message.
pub fn input_event(message: &Message) -> Option<(u16, u16, u32)> {
    if message.tag == MSG_INPUT_EVENT && message.len >= 3 {
        Some((
            (message.words[0] & 0xffff) as u16,
            (message.words[1] & 0xffff) as u16,
            message.words[2],
        ))
    } else {
        None
    }
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn syscall3(number: u64, arg0: u64, arg1: u64, arg2: u64) -> u64 {
    let result: u64;
    core::arch::asm!(
        "svc #0",
        in("x8") number,
        inout("x0") arg0 => result,
        in("x1") arg1,
        in("x2") arg2,
        options(nostack),
    );
    result
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn syscall4(number: u64, arg0: u64, arg1: u64, arg2: u64, arg3: u64) -> u64 {
    let result: u64;
    core::arch::asm!(
        "svc #0",
        in("x8") number,
        inout("x0") arg0 => result,
        in("x1") arg1,
        in("x2") arg2,
        in("x3") arg3,
        options(nostack),
    );
    result
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn syscall6(
    number: u64,
    arg0: u64,
    arg1: u64,
    arg2: u64,
    arg3: u64,
    arg4: u64,
    arg5: u64,
) -> u64 {
    let result: u64;
    core::arch::asm!(
        "svc #0",
        in("x8") number,
        inout("x0") arg0 => result,
        in("x1") arg1,
        in("x2") arg2,
        in("x3") arg3,
        in("x4") arg4,
        in("x5") arg5,
        options(nostack),
    );
    result
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn syscall3(number: u64, arg0: u64, arg1: u64, arg2: u64) -> u64 {
    let result: u64;
    core::arch::asm!(
        "int 0x80",
        inlateout("rax") number => result,
        in("rdi") arg0,
        in("rsi") arg1,
        in("rdx") arg2,
        out("rcx") _,
        out("r11") _,
        options(nostack),
    );
    result
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn syscall4(number: u64, arg0: u64, arg1: u64, arg2: u64, arg3: u64) -> u64 {
    let result: u64;
    core::arch::asm!(
        "int 0x80",
        inlateout("rax") number => result,
        in("rdi") arg0,
        in("rsi") arg1,
        in("rdx") arg2,
        in("r10") arg3,
        out("rcx") _,
        out("r11") _,
        options(nostack),
    );
    result
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn syscall6(
    number: u64,
    arg0: u64,
    arg1: u64,
    arg2: u64,
    arg3: u64,
    arg4: u64,
    arg5: u64,
) -> u64 {
    let result: u64;
    core::arch::asm!(
        "int 0x80",
        inlateout("rax") number => result,
        in("rdi") arg0,
        in("rsi") arg1,
        in("rdx") arg2,
        in("r10") arg3,
        in("r8") arg4,
        in("r9") arg5,
        out("rcx") _,
        out("r11") _,
        options(nostack),
    );
    result
}

fn decode(value: u64) -> SysResult<u64> {
    let signed = value as i64;
    if signed < 0 {
        Err(signed)
    } else {
        Ok(value)
    }
}

pub fn write(bytes: &[u8]) -> SysResult<()> {
    // SAFETY: kernel write copies from this user slice; exit never returns.
    let value = unsafe { syscall3(SYSCALL_WRITE, 1, bytes.as_ptr() as u64, bytes.len() as u64) };
    decode(value).map(|_| ())
}

pub fn exit(code: u32) -> ! {
    // SAFETY: native exit terminates the current thread.
    unsafe {
        syscall3(SYSCALL_EXIT, code as u64, 0, 0);
    }
    loop {}
}

/// Create a second user thread in the current process/address space.
pub fn thread_create(entry: u64, stack_top: u64, tls: u64) -> SysResult<()> {
    let value = unsafe { syscall3(SYSCALL_THREAD_CREATE, entry, stack_top, tls) };
    decode(value).map(|_| ())
}

pub fn endpoint_create() -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_ENDPOINT_CREATE, 0, 0, 0) };
    decode(value).map(|value| value as u32)
}

pub fn cap_dup(handle: u32, rights: u32) -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_CAP_DUP, handle as u64, rights as u64, 0) };
    decode(value).map(|value| value as u32)
}

pub fn cap_revoke(handle: u32) -> SysResult<()> {
    let value = unsafe { syscall3(SYSCALL_CAP_REVOKE, handle as u64, 0, 0) };
    decode(value).map(|_| ())
}

pub fn endpoint_send(handle: u32, message: &Message) -> SysResult<()> {
    let value = unsafe {
        syscall3(
            SYSCALL_ENDPOINT_SEND,
            handle as u64,
            message as *const Message as u64,
            0,
        )
    };
    decode(value).map(|_| ())
}

/// Send a message whose 64-byte address is supplied as a user virtual address.
/// The kernel validates the pointer exactly as for the safe `endpoint_send`
/// wrapper; this form lets a service point at shared memory without creating a
/// Rust reference first.
pub fn endpoint_send_at(handle: u32, message_address: u64) -> SysResult<()> {
    let value = unsafe { syscall3(SYSCALL_ENDPOINT_SEND, handle as u64, message_address, 0) };
    decode(value).map(|_| ())
}

pub fn endpoint_recv(handle: u32) -> SysResult<Message> {
    let mut message = Message::new(0);
    let value = unsafe {
        syscall3(
            SYSCALL_ENDPOINT_RECV,
            handle as u64,
            &mut message as *mut Message as u64,
            0,
        )
    };
    decode(value).map(|_| message)
}

pub fn endpoint_send_blocking(handle: u32, message: &Message) -> SysResult<()> {
    loop {
        let value = unsafe {
            syscall3(
                SYSCALL_ENDPOINT_SEND,
                handle as u64,
                message as *const Message as u64,
                FLAG_BLOCK,
            )
        };
        match decode(value) {
            Ok(_) => return Ok(()),
            Err(ERROR_WOULD_BLOCK) => continue,
            Err(error) => return Err(error),
        }
    }
}

pub fn endpoint_recv_blocking(handle: u32) -> SysResult<Message> {
    loop {
        let mut message = Message::new(0);
        let value = unsafe {
            syscall3(
                SYSCALL_ENDPOINT_RECV,
                handle as u64,
                &mut message as *mut Message as u64,
                FLAG_BLOCK,
            )
        };
        match decode(value) {
            Ok(_) => return Ok(message),
            Err(ERROR_WOULD_BLOCK) => continue,
            Err(error) => return Err(error),
        }
    }
}

pub fn endpoint_send_cap(handle: u32, message: &Message, cap: u32) -> SysResult<()> {
    let value = unsafe {
        syscall4(
            SYSCALL_ENDPOINT_SEND_CAP,
            handle as u64,
            message as *const Message as u64,
            cap as u64,
            0,
        )
    };
    decode(value).map(|_| ())
}

pub fn endpoint_send_cap_blocking(handle: u32, message: &Message, cap: u32) -> SysResult<()> {
    loop {
        let value = unsafe {
            syscall4(
                SYSCALL_ENDPOINT_SEND_CAP,
                handle as u64,
                message as *const Message as u64,
                cap as u64,
                FLAG_BLOCK,
            )
        };
        match decode(value) {
            Ok(_) => return Ok(()),
            Err(ERROR_WOULD_BLOCK) => continue,
            Err(error) => return Err(error),
        }
    }
}

#[derive(Clone, Copy)]
pub struct ReceivedCap {
    pub message: Message,
    pub sender_badge: u32,
    pub capability: u32,
}

fn recv_cap_once(handle: u32, flag: u64) -> SysResult<ReceivedCap> {
    let mut message = Message::new(0);
    let mut capability = 0u32;
    let value = unsafe {
        syscall4(
            SYSCALL_ENDPOINT_RECV_CAP,
            handle as u64,
            &mut message as *mut Message as u64,
            &mut capability as *mut u32 as u64,
            flag,
        )
    };
    let badge = match decode(value) {
        Ok(badge) => badge as u32,
        Err(error) => return Err(error),
    };
    Ok(ReceivedCap {
        message,
        sender_badge: badge,
        capability,
    })
}

pub fn endpoint_recv_cap(handle: u32) -> SysResult<ReceivedCap> {
    recv_cap_once(handle, 0)
}

pub fn endpoint_recv_cap_blocking(handle: u32) -> SysResult<ReceivedCap> {
    loop {
        match recv_cap_once(handle, FLAG_BLOCK) {
            Ok(received) => return Ok(received),
            Err(ERROR_WOULD_BLOCK) => continue,
            Err(error) => return Err(error),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DeviceDescription {
    pub kind: u32,
    pub device_id: u32,
    pub mmio_base: u64,
    pub mmio_len: u64,
    pub irq: u32,
    pub pci_bus: u8,
    pub pci_device: u8,
    pub pci_function: u8,
    pub pci_bar: u8,
    pub common_offset: u32,
    pub isr_offset: u32,
    pub device_offset: u32,
    pub notify_offset: u32,
    pub notify_multiplier: u32,
    pub reserved: u32,
}

impl DeviceDescription {
    pub const fn empty() -> DeviceDescription {
        DeviceDescription {
            kind: DEVICE_KIND_UNKNOWN,
            device_id: 0,
            mmio_base: 0,
            mmio_len: 0,
            irq: 0,
            pci_bus: 0,
            pci_device: 0,
            pci_function: 0,
            pci_bar: 0,
            common_offset: 0,
            isr_offset: 0,
            device_offset: 0,
            notify_offset: 0,
            notify_multiplier: 0,
            reserved: 0,
        }
    }
}

pub fn device_info(handle: u32) -> SysResult<DeviceDescription> {
    let mut info = DeviceDescription::empty();
    let value = unsafe {
        syscall3(
            SYSCALL_DEVICE_INFO,
            handle as u64,
            &mut info as *mut DeviceDescription as u64,
            0,
        )
    };
    decode(value).map(|_| info)
}

pub fn device_count(directory: u32) -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_DEVICE_COUNT, directory as u64, 0, 0) };
    decode(value).map(|value| value as u32)
}

pub fn device_claim(directory: u32, index: u32) -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_DEVICE_CLAIM, directory as u64, index as u64, 0) };
    decode(value).map(|value| value as u32)
}

pub fn device_map(handle: u32) -> SysResult<u64> {
    let value = unsafe { syscall3(SYSCALL_DEVICE_MAP, handle as u64, 0, 0) };
    decode(value)
}

pub fn device_irq_wait(handle: u32, block: bool) -> SysResult<()> {
    let value = unsafe {
        syscall3(
            SYSCALL_DEVICE_IRQ_WAIT,
            handle as u64,
            if block { FLAG_BLOCK } else { 0 },
            0,
        )
    };
    decode(value).map(|_| ())
}

pub fn device_irq_wait_blocking(handle: u32) -> SysResult<()> {
    loop {
        match device_irq_wait(handle, true) {
            Ok(()) => return Ok(()),
            Err(ERROR_WOULD_BLOCK) => continue,
            Err(error) => return Err(error),
        }
    }
}

pub fn device_irq_ack(handle: u32) -> SysResult<()> {
    let value = unsafe { syscall3(SYSCALL_DEVICE_IRQ_ACK, handle as u64, 0, 0) };
    decode(value).map(|_| ())
}

pub fn dma_create(pages: u32, surface: bool) -> SysResult<u32> {
    let flags = if surface { DMA_FLAG_SURFACE } else { 0 };
    let value = unsafe { syscall3(SYSCALL_DMA_CREATE, pages as u64, flags as u64, 0) };
    decode(value).map(|value| value as u32)
}

pub fn dma_map(handle: u32) -> SysResult<u64> {
    let value = unsafe { syscall3(SYSCALL_DMA_MAP, handle as u64, 0, 0) };
    decode(value)
}

pub fn dma_phys(handle: u32) -> SysResult<u64> {
    let value = unsafe { syscall3(SYSCALL_DMA_PHYS, handle as u64, 0, 0) };
    decode(value)
}

pub fn notification_create() -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_NOTIFICATION_CREATE, 0, 0, 0) };
    decode(value).map(|value| value as u32)
}

pub fn notification_signal(handle: u32, mask: u32) -> SysResult<()> {
    let value = unsafe { syscall3(SYSCALL_NOTIFICATION_SIGNAL, handle as u64, mask as u64, 0) };
    decode(value).map(|_| ())
}

pub fn notification_wait(handle: u32, mask: u32, blocking: bool) -> SysResult<u32> {
    loop {
        let mut bits = 0u32;
        let flag = if blocking { FLAG_BLOCK } else { 0 };
        let value = unsafe {
            syscall4(
                SYSCALL_NOTIFICATION_WAIT,
                handle as u64,
                mask as u64,
                &mut bits as *mut u32 as u64,
                flag,
            )
        };
        match decode(value) {
            Ok(_) => return Ok(bits),
            Err(ERROR_WOULD_BLOCK) if blocking => continue,
            Err(error) => return Err(error),
        }
    }
}

pub fn spawn(name: &[u8], cap0: u32, cap1: u32, cap2: u32, cap3: u32) -> SysResult<u32> {
    if name.is_empty() || name.len() > 16 {
        return Err(ERROR_INVALID_ARGUMENT);
    }
    let value = unsafe {
        syscall6(
            SYSCALL_SPAWN,
            name.as_ptr() as u64,
            name.len() as u64,
            cap0 as u64,
            cap1 as u64,
            cap2 as u64,
            cap3 as u64,
        )
    };
    decode(value).map(|value| value as u32)
}

pub fn spawn_caps(name: &[u8], caps: &[u32]) -> SysResult<u32> {
    if name.is_empty() || name.len() > 16 || caps.is_empty() || caps.len() > 8 {
        return Err(ERROR_INVALID_ARGUMENT);
    }
    let mut handles = [0u32; 8];
    let mut index = 0usize;
    while index < caps.len() {
        handles[index] = caps[index];
        index += 1;
    }
    let value = unsafe {
        syscall6(
            SYSCALL_SPAWN_CAPS,
            name.as_ptr() as u64,
            name.len() as u64,
            handles.as_ptr() as u64,
            caps.len() as u64,
            0,
            0,
        )
    };
    decode(value).map(|value| value as u32)
}

pub fn getpid() -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_GETPID, 0, 0, 0) };
    decode(value).map(|value| value as u32)
}

pub fn monotonic_ticks() -> SysResult<u64> {
    let value = unsafe { syscall3(SYSCALL_CLOCK, 0, 0, 0) };
    decode(value)
}

pub fn monotonic_millis() -> u64 {
    match monotonic_ticks() {
        Ok(ticks) => ticks * 10,
        Err(_) => 0,
    }
}

pub fn sleep_until(deadline_ticks: u64) -> SysResult<()> {
    loop {
        let now = monotonic_ticks()?;
        if now >= deadline_ticks {
            return Ok(());
        }
        let value = unsafe { syscall3(SYSCALL_SLEEP_UNTIL, deadline_ticks, 0, 0) };
        match decode(value) {
            Ok(_) => return Ok(()),
            Err(ERROR_WOULD_BLOCK) => continue,
            Err(error) => return Err(error),
        }
    }
}

pub fn sleep_millis(milliseconds: u64) -> SysResult<()> {
    let ticks = (milliseconds + 9) / 10;
    let deadline = monotonic_ticks()?.saturating_add(ticks);
    sleep_until(deadline)
}

pub fn counter() -> SysResult<u64> {
    let value = unsafe { syscall3(SYSCALL_COUNTER, 0, 0, 0) };
    decode(value)
}

pub fn counter_freq() -> SysResult<u64> {
    let value = unsafe { syscall3(SYSCALL_COUNTER_FREQ, 0, 0, 0) };
    decode(value)
}

pub fn getppid() -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_GETPPID, 0, 0, 0) };
    decode(value).map(|value| value as u32)
}

pub fn process_pid(handle: u32) -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_PROCESS_PID, handle as u64, 0, 0) };
    decode(value).map(|value| value as u32)
}

pub fn upcall_signal(handle: u32, bits: u32) -> SysResult<()> {
    let value = unsafe { syscall3(SYSCALL_UPCALL_SIGNAL, handle as u64, bits as u64, 0) };
    decode(value).map(|_| ())
}

pub fn process_self() -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_PROCESS_SELF, 0, 0, 0) };
    decode(value).map(|value| value as u32)
}

pub fn shared_create(pages: u32) -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_SHARED_CREATE, pages as u64, 0, 0) };
    decode(value).map(|value| value as u32)
}

pub fn shared_map(handle: u32) -> SysResult<u64> {
    let value = unsafe { syscall3(SYSCALL_SHARED_MAP, handle as u64, 0, 0) };
    decode(value).map(|value| value)
}

/// Map zeroed anonymous pages into the current user window. Returns the base
/// address; mappings are append-only until process teardown.
pub fn anon_map(pages: u64) -> SysResult<u64> {
    let value = unsafe { syscall3(SYSCALL_ANON_MAP, pages, 0, 0) };
    decode(value).map(|value| value)
}

pub fn anon_unmap(address: u64, pages: u64) -> SysResult<()> {
    let value = unsafe { syscall3(SYSCALL_ANON_UNMAP, address, pages, 0) };
    decode(value).map(|_| ())
}

pub fn anon_protect(address: u64, pages: u64, writable: bool) -> SysResult<()> {
    let value = unsafe {
        syscall3(
            SYSCALL_ANON_PROTECT,
            address,
            pages,
            if writable { 1 } else { 0 },
        )
    };
    decode(value).map(|_| ())
}

pub fn exec(name: &[u8]) -> SysResult<()> {
    if name.is_empty() || name.len() > 16 {
        return Err(ERROR_INVALID_ARGUMENT);
    }
    let value = unsafe { syscall3(SYSCALL_EXEC, name.as_ptr() as u64, name.len() as u64, 0) };
    decode(value).map(|_| ())
}

pub fn wait(handle: u32) -> SysResult<u32> {
    let value = unsafe { syscall3(SYSCALL_WAIT, handle as u64, 0, 0) };
    decode(value).map(|value| value as u32)
}

pub fn wait_blocking(handle: u32) -> SysResult<u32> {
    loop {
        let value = unsafe { syscall3(SYSCALL_WAIT, handle as u64, FLAG_BLOCK, 0) };
        match decode(value) {
            Ok(code) => return Ok(code as u32),
            Err(ERROR_WOULD_BLOCK) => continue,
            Err(error) => return Err(error),
        }
    }
}

pub fn console_read() -> SysResult<u8> {
    let value = unsafe { syscall3(SYSCALL_CONSOLE_READ, 0, 0, 0) };
    decode(value).map(|value| value as u8)
}
