//! Native M3.2 capability syscall dispatch.
//!
//! The architecture trap handlers map their register conventions onto
//! `(number, args[0..6])` and call `try_dispatch`. Legacy M2 write/exit remain
//! in the architecture-specific handlers; capability syscalls use the native
//! signed-word result (non-negative success, negative `Error::as_wire()`).
//! A native syscall that registers the current thread on an object wait queue
//! returns the kernel-internal `SYSCALL_BLOCKED` sentinel; the architecture
//! trap handler converts it to `WouldBlock` in the saved user frame and blocks
//! the thread, so the user runtime retries after a wake.

use crate::process::Blockable;
use capax_abi::{
    Badge, DeviceDescription, Error, Handle, Message, Rights, SysResult, DMA_FLAG_SURFACE,
    SYSCALL_ANON_MAP, SYSCALL_ANON_PROTECT, SYSCALL_ANON_UNMAP, SYSCALL_CAP_DUP,
    SYSCALL_CAP_REVOKE, SYSCALL_CLOCK, SYSCALL_CONSOLE_READ, SYSCALL_COUNTER, SYSCALL_COUNTER_FREQ,
    SYSCALL_DEVICE_CLAIM, SYSCALL_DEVICE_COUNT, SYSCALL_DEVICE_INFO, SYSCALL_DEVICE_IRQ_ACK,
    SYSCALL_DEVICE_IRQ_WAIT, SYSCALL_DEVICE_MAP, SYSCALL_DMA_CREATE, SYSCALL_DMA_MAP,
    SYSCALL_DMA_PHYS, SYSCALL_ENDPOINT_CREATE, SYSCALL_ENDPOINT_RECV, SYSCALL_ENDPOINT_RECV_CAP,
    SYSCALL_ENDPOINT_SEND, SYSCALL_ENDPOINT_SEND_CAP, SYSCALL_EXEC, SYSCALL_GETPID,
    SYSCALL_GETPPID, SYSCALL_NOTIFICATION_CREATE, SYSCALL_NOTIFICATION_SIGNAL,
    SYSCALL_NOTIFICATION_WAIT, SYSCALL_PROCESS_PID, SYSCALL_PROCESS_SELF, SYSCALL_SHARED_CREATE,
    SYSCALL_SHARED_MAP, SYSCALL_SLEEP_UNTIL, SYSCALL_SPAWN, SYSCALL_SPAWN_CAPS,
    SYSCALL_THREAD_CREATE, SYSCALL_THREAD_EXIT, SYSCALL_THREAD_TLS_GET, SYSCALL_THREAD_TLS_SET,
    SYSCALL_UPCALL_ARM, SYSCALL_UPCALL_RETURN, SYSCALL_UPCALL_SIGNAL, SYSCALL_WAIT,
};

/// Internal sentinel, never part of the user ABI.
pub const SYSCALL_BLOCKED: isize = isize::MIN;

/// Native blocking waits are enabled on all SMP targets. The architecture trap
/// handler converts `SYSCALL_BLOCKED` into `WouldBlock` in the saved user frame
/// and blocks the current thread until the object wait queue wakes it.
fn blocking_requested(flag: usize) -> bool {
    flag & 1 != 0
}

fn handle_result(result: SysResult<Handle>) -> isize {
    match result {
        Ok(handle) => handle.raw() as isize,
        Err(error) => error.as_wire(),
    }
}

fn unit_result(result: SysResult<()>) -> isize {
    match result {
        Ok(()) => 0,
        Err(error) => error.as_wire(),
    }
}

fn endpoint_send(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    let mut bytes = [0u8; 64];
    if !crate::arch::copy_from_user_current(args[1] as u64, &mut bytes) {
        return Error::InvalidAddress.as_wire();
    }
    let message = match Message::from_bytes(&bytes) {
        Some(message) => message,
        None => return Error::InvalidArgument.as_wire(),
    };
    let block = blocking_requested(args[2]);
    match crate::process::endpoint_send_blockable(process, handle, message, block) {
        Ok(Blockable::Ready(())) => 0,
        Ok(Blockable::Blocked) => SYSCALL_BLOCKED,
        Err(error) => error.as_wire(),
    }
}

fn endpoint_recv(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    let pointer = args[1] as u64;
    if !crate::arch::validate_user_write_current(pointer, core::mem::size_of::<Message>()) {
        return Error::InvalidAddress.as_wire();
    }
    let block = blocking_requested(args[2]);
    let received = match crate::process::endpoint_recv_blockable(process, handle, block) {
        Ok(Blockable::Ready(received)) => received,
        Ok(Blockable::Blocked) => return SYSCALL_BLOCKED,
        Err(error) => return error.as_wire(),
    };
    let badge = received.sender_badge().value();
    if badge > 0x7fff_ffff {
        return Error::Overflow.as_wire();
    }
    let bytes = received.message().to_bytes();
    if !crate::arch::copy_to_user_current(pointer, &bytes) {
        return Error::InvalidAddress.as_wire();
    }
    badge as isize
}

fn endpoint_send_cap(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    let mut bytes = [0u8; 64];
    if !crate::arch::copy_from_user_current(args[1] as u64, &mut bytes) {
        return Error::InvalidAddress.as_wire();
    }
    let message = match Message::from_bytes(&bytes) {
        Some(message) => message,
        None => return Error::InvalidArgument.as_wire(),
    };
    let cap = Handle::from_raw(args[2] as u32);
    let block = blocking_requested(args[3]);
    match crate::process::endpoint_send_cap_blockable(process, handle, message, cap, block) {
        Ok(Blockable::Ready(())) => 0,
        Ok(Blockable::Blocked) => SYSCALL_BLOCKED,
        Err(error) => error.as_wire(),
    }
}

fn endpoint_recv_cap(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    let message_pointer = args[1] as u64;
    let cap_pointer = args[2] as u64;
    if !crate::arch::validate_user_write_current(message_pointer, core::mem::size_of::<Message>())
        || !crate::arch::validate_user_write_current(cap_pointer, core::mem::size_of::<u32>())
    {
        return Error::InvalidAddress.as_wire();
    }
    let block = blocking_requested(args[3]);
    let (received, new_handle) =
        match crate::process::endpoint_recv_cap_blockable(process, handle, block) {
            Ok(Blockable::Ready(received)) => received,
            Ok(Blockable::Blocked) => return SYSCALL_BLOCKED,
            Err(error) => return error.as_wire(),
        };
    let badge = received.sender_badge().value();
    if badge > 0x7fff_ffff {
        return Error::Overflow.as_wire();
    }
    let bytes = received.message().to_bytes();
    if !crate::arch::copy_to_user_current(message_pointer, &bytes) {
        return Error::InvalidAddress.as_wire();
    }
    let raw = new_handle.map(|handle| handle.raw()).unwrap_or(0);
    if !crate::arch::copy_to_user_current(cap_pointer, &raw.to_le_bytes()) {
        return Error::InvalidAddress.as_wire();
    }
    badge as isize
}

fn spawn(process: usize, args: [usize; 6]) -> isize {
    let pointer = args[0] as u64;
    let length = args[1];
    if length == 0 || length > 16 {
        return Error::InvalidArgument.as_wire();
    }
    let mut name = [0u8; 16];
    if !crate::arch::copy_from_user_current(pointer, &mut name[..length]) {
        return Error::InvalidAddress.as_wire();
    }
    let cap0 = if args[2] == 0 {
        None
    } else {
        Some(Handle::from_raw(args[2] as u32))
    };
    let cap1 = if args[3] == 0 {
        None
    } else {
        Some(Handle::from_raw(args[3] as u32))
    };
    let cap2 = if args[4] == 0 {
        None
    } else {
        Some(Handle::from_raw(args[4] as u32))
    };
    let cap3 = if args[5] == 0 {
        None
    } else {
        Some(Handle::from_raw(args[5] as u32))
    };
    handle_result(crate::process::spawn_child(
        process,
        &name[..length],
        cap0,
        cap1,
        cap2,
        cap3,
    ))
}

fn spawn_caps(process: usize, args: [usize; 6]) -> isize {
    let pointer = args[0] as u64;
    let length = args[1];
    if length == 0 || length > 16 {
        return Error::InvalidArgument.as_wire();
    }
    let mut name = [0u8; 16];
    if !crate::arch::copy_from_user_current(pointer, &mut name[..length]) {
        return Error::InvalidAddress.as_wire();
    }
    let count = args[3];
    if count == 0 || count > 8 {
        return Error::InvalidArgument.as_wire();
    }
    let mut raw = [0u8; 32];
    if !crate::arch::copy_from_user_current(args[2] as u64, &mut raw[..count * 4]) {
        return Error::InvalidAddress.as_wire();
    }
    let mut handles = [None; 8];
    let mut index = 0usize;
    while index < count {
        let value = (raw[index * 4] as u32)
            | ((raw[index * 4 + 1] as u32) << 8)
            | ((raw[index * 4 + 2] as u32) << 16)
            | ((raw[index * 4 + 3] as u32) << 24);
        handles[index] = if value == 0 {
            None
        } else {
            Some(Handle::from_raw(value))
        };
        index += 1;
    }
    if handles[0].is_none() {
        return Error::InvalidArgument.as_wire();
    }
    handle_result(crate::process::spawn_child_caps(
        process,
        &name[..length],
        handles,
    ))
}

fn device_count(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    match crate::process::device_count(process, handle) {
        Ok(count) => count as isize,
        Err(error) => error.as_wire(),
    }
}

fn device_info(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    let pointer = args[1] as u64;
    if !crate::arch::validate_user_write_current(pointer, core::mem::size_of::<DeviceDescription>())
    {
        return Error::InvalidAddress.as_wire();
    }
    let description = match crate::process::device_info(process, handle) {
        Ok(description) => description,
        Err(error) => return error.as_wire(),
    };
    // SAFETY: DeviceDescription has an explicit trailing reserved word, so every
    // byte is initialized; the destination was validated above.
    let bytes = unsafe {
        core::slice::from_raw_parts(
            &description as *const DeviceDescription as *const u8,
            core::mem::size_of::<DeviceDescription>(),
        )
    };
    if !crate::arch::copy_to_user_current(pointer, bytes) {
        return Error::InvalidAddress.as_wire();
    }
    0
}

fn device_claim(process: usize, args: [usize; 6]) -> isize {
    let directory = Handle::from_raw(args[0] as u32);
    handle_result(crate::process::device_claim(process, directory, args[1]))
}

fn device_map(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    match crate::process::device_map(process, handle) {
        Ok(address) => address as isize,
        Err(error) => error.as_wire(),
    }
}

fn device_irq_wait(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    let block = blocking_requested(args[1]);
    match crate::process::device_irq_wait(process, handle, block) {
        Ok(Blockable::Ready(())) => 0,
        Ok(Blockable::Blocked) => SYSCALL_BLOCKED,
        Err(error) => error.as_wire(),
    }
}

fn device_irq_ack(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    unit_result(crate::process::device_irq_ack(process, handle))
}

fn dma_create(process: usize, args: [usize; 6]) -> isize {
    handle_result(crate::process::create_dma_buffer(process, args[0], args[1]))
}

fn dma_map(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    match crate::process::map_dma_buffer(process, handle) {
        Ok(address) => address as isize,
        Err(error) => error.as_wire(),
    }
}

fn dma_phys(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    match crate::process::dma_physical(process, handle) {
        Ok(address) => address as isize,
        Err(error) => error.as_wire(),
    }
}

fn shared_create(process: usize, args: [usize; 6]) -> isize {
    let pages = args[0];
    handle_result(crate::process::create_shared_memory(process, pages))
}

fn shared_map(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    match crate::process::map_shared_memory(process, handle) {
        Ok(address) => address as isize,
        Err(error) => error.as_wire(),
    }
}

fn console_read() -> isize {
    match crate::arch::serial_try_read_byte() {
        Some(byte) => byte as isize,
        None => Error::WouldBlock.as_wire(),
    }
}

fn wait(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    let block = blocking_requested(args[1]);
    match crate::process::wait_child_blockable(process, handle, block) {
        Ok(Blockable::Ready(code)) => code as isize,
        Ok(Blockable::Blocked) => SYSCALL_BLOCKED,
        Err(error) => error.as_wire(),
    }
}

fn notification_wait(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    let mask = args[1] as u32;
    let pointer = args[2] as u64;
    if !crate::arch::validate_user_write_current(pointer, core::mem::size_of::<u32>()) {
        return Error::InvalidAddress.as_wire();
    }
    let block = blocking_requested(args[3]);
    let bits = match crate::process::notification_take_blockable(process, handle, mask, block) {
        Ok(Blockable::Ready(bits)) => bits,
        Ok(Blockable::Blocked) => return SYSCALL_BLOCKED,
        Err(error) => return error.as_wire(),
    };
    let bytes = bits.to_le_bytes();
    if !crate::arch::copy_to_user_current(pointer, &bytes) {
        return Error::InvalidAddress.as_wire();
    }
    0
}

/// Dispatch against an explicit process. The kernel self-test uses this entry
/// before the scheduler has a current user thread.
pub fn dispatch_for_process(process: usize, number: u32, args: [usize; 6]) -> Option<isize> {
    match number {
        SYSCALL_ENDPOINT_CREATE => Some(handle_result(crate::process::create_endpoint(process))),
        SYSCALL_CAP_DUP => {
            let handle = Handle::from_raw(args[0] as u32);
            let rights = match Rights::from_bits(args[1] as u32) {
                Some(rights) => rights,
                None => return Some(Error::InvalidArgument.as_wire()),
            };
            Some(handle_result(crate::process::duplicate_cap(
                process, handle, rights,
            )))
        }
        SYSCALL_CAP_REVOKE => {
            let handle = Handle::from_raw(args[0] as u32);
            Some(unit_result(crate::process::revoke_cap(process, handle)))
        }
        SYSCALL_ENDPOINT_SEND => Some(endpoint_send(process, args)),
        SYSCALL_ENDPOINT_RECV => Some(endpoint_recv(process, args)),
        SYSCALL_ENDPOINT_SEND_CAP => Some(endpoint_send_cap(process, args)),
        SYSCALL_ENDPOINT_RECV_CAP => Some(endpoint_recv_cap(process, args)),
        SYSCALL_DEVICE_COUNT => Some(device_count(process, args)),
        SYSCALL_DEVICE_INFO => Some(device_info(process, args)),
        SYSCALL_DEVICE_CLAIM => Some(device_claim(process, args)),
        SYSCALL_DEVICE_MAP => Some(device_map(process, args)),
        SYSCALL_DEVICE_IRQ_WAIT => Some(device_irq_wait(process, args)),
        SYSCALL_DEVICE_IRQ_ACK => Some(device_irq_ack(process, args)),
        SYSCALL_DMA_CREATE => Some(dma_create(process, args)),
        SYSCALL_DMA_MAP => Some(dma_map(process, args)),
        SYSCALL_DMA_PHYS => Some(dma_phys(process, args)),
        SYSCALL_NOTIFICATION_CREATE => {
            Some(handle_result(crate::process::create_notification(process)))
        }
        SYSCALL_NOTIFICATION_SIGNAL => {
            let handle = Handle::from_raw(args[0] as u32);
            let mask = args[1] as u32;
            Some(unit_result(
                crate::process::notification_signal(process, handle, mask).map(|_| ()),
            ))
        }
        SYSCALL_NOTIFICATION_WAIT => Some(notification_wait(process, args)),
        SYSCALL_SPAWN => Some(spawn(process, args)),
        SYSCALL_SPAWN_CAPS => Some(spawn_caps(process, args)),
        SYSCALL_GETPID => match crate::process::process_id(process) {
            Some(pid) if pid <= 0x7fff_ffff => Some(pid as isize),
            _ => Some(Error::NotFound.as_wire()),
        },
        SYSCALL_GETPPID => match crate::process::process_ppid(process) {
            Some(pid) if pid <= 0x7fff_ffff => Some(pid as isize),
            _ => Some(Error::NotFound.as_wire()),
        },
        SYSCALL_PROCESS_SELF => Some(handle_result(crate::process::self_process_handle(process))),
        SYSCALL_PROCESS_PID => {
            let handle = Handle::from_raw(args[0] as u32);
            Some(match crate::process::handle_process_id(process, handle) {
                Ok(pid) if pid <= 0x7fff_ffff => pid as isize,
                Ok(_) => Error::Overflow.as_wire(),
                Err(error) => error.as_wire(),
            })
        }
        SYSCALL_WAIT => Some(wait(process, args)),
        SYSCALL_CONSOLE_READ => Some(console_read()),
        SYSCALL_EXEC => Some(Error::NotSupported.as_wire()),
        SYSCALL_CLOCK => Some(crate::percpu::monotonic_ticks() as isize),
        SYSCALL_SLEEP_UNTIL => Some(sleep_until(args)),
        SYSCALL_COUNTER => Some(crate::arch::counter() as isize),
        SYSCALL_COUNTER_FREQ => Some(crate::arch::counter_freq() as isize),
        SYSCALL_UPCALL_ARM => Some(upcall_arm(process, args)),
        SYSCALL_UPCALL_SIGNAL => Some(upcall_signal(process, args)),
        SYSCALL_UPCALL_RETURN => Some(Error::NotSupported.as_wire()),
        SYSCALL_THREAD_CREATE => Some(thread_create(process, args)),
        SYSCALL_THREAD_EXIT => Some(Error::NotSupported.as_wire()),
        SYSCALL_THREAD_TLS_SET => Some(if crate::sched::set_current_thread_tls(args[0]) {
            0
        } else {
            Error::NotFound.as_wire()
        }),
        SYSCALL_THREAD_TLS_GET => Some(match crate::sched::current_thread_tls() {
            Some(tls) => tls as isize,
            None => Error::NotFound.as_wire(),
        }),
        SYSCALL_SHARED_CREATE => Some(shared_create(process, args)),
        SYSCALL_SHARED_MAP => Some(shared_map(process, args)),
        SYSCALL_ANON_MAP => Some(
            match crate::process::map_anonymous_pages(process, args[0]) {
                Ok(address) => address as isize,
                Err(error) => error.as_wire(),
            },
        ),
        SYSCALL_ANON_UNMAP => Some(
            match crate::process::unmap_anonymous_pages(process, args[0] as u64, args[1]) {
                Ok(()) => 0,
                Err(error) => error.as_wire(),
            },
        ),
        SYSCALL_ANON_PROTECT => Some(
            match crate::process::protect_anonymous_pages(
                process,
                args[0] as u64,
                args[1],
                args[2] != 0,
            ) {
                Ok(()) => 0,
                Err(error) => error.as_wire(),
            },
        ),
        _ => None,
    }
}

fn thread_create(process: usize, args: [usize; 6]) -> isize {
    let entry = args[0] as u64;
    let stack = args[1] as u64;
    let tls = args[2];
    if entry == 0 || stack == 0 || stack & 0xf != 0 {
        return Error::InvalidArgument.as_wire();
    }
    let address_space = match crate::sched::current_address_space() {
        Some(root) => root,
        None => return Error::NotFound.as_wire(),
    };
    match crate::sched::create_user_thread_for_process_tls(
        1,
        process,
        address_space,
        entry,
        stack,
        tls,
    ) {
        Some(_) => 0,
        None => Error::OutOfMemory.as_wire(),
    }
}

fn upcall_arm(process: usize, args: [usize; 6]) -> isize {
    let entry = args[0] as u64;
    let link = args[1] as u64;
    let mask = args[2] as u32;
    if entry == 0 || link == 0 {
        return Error::InvalidArgument.as_wire();
    }
    if crate::upcall::arm(process, entry, link, mask) {
        0
    } else {
        Error::NotFound.as_wire()
    }
}

fn upcall_signal(process: usize, args: [usize; 6]) -> isize {
    let handle = Handle::from_raw(args[0] as u32);
    let bits = args[1] as u32;
    if bits == 0 {
        return Error::InvalidArgument.as_wire();
    }
    let target = match crate::process::handle_process(process, handle, Rights::SIGNAL) {
        Ok(target) => target,
        Err(error) => return error.as_wire(),
    };
    let deliverable = crate::upcall::signal(target, bits);
    if deliverable {
        let _ = crate::sched::wake_process(target);
    }
    0
}

fn sleep_until(args: [usize; 6]) -> isize {
    let deadline = args[0] as u64;
    let now = crate::percpu::monotonic_ticks() as u64;
    if deadline <= now {
        return 0;
    }
    let current = match crate::sched::current_thread() {
        Some(current) => current,
        None => return Error::NotFound.as_wire(),
    };
    if !crate::sleep::register(current, deadline) {
        return Error::Busy.as_wire();
    }
    SYSCALL_BLOCKED
}

/// Dispatch for the currently running user thread. Returns `None` when the
/// number is not a native capability syscall so the legacy trap path can
/// preserve its M2 write/exit behavior.
pub fn try_dispatch(number: u32, args: [usize; 6]) -> Option<isize> {
    match number {
        SYSCALL_ENDPOINT_CREATE
        | SYSCALL_CAP_DUP
        | SYSCALL_CAP_REVOKE
        | SYSCALL_ENDPOINT_SEND
        | SYSCALL_ENDPOINT_RECV
        | SYSCALL_ENDPOINT_SEND_CAP
        | SYSCALL_ENDPOINT_RECV_CAP
        | SYSCALL_DEVICE_COUNT
        | SYSCALL_DEVICE_INFO
        | SYSCALL_DEVICE_CLAIM
        | SYSCALL_DEVICE_MAP
        | SYSCALL_DEVICE_IRQ_WAIT
        | SYSCALL_DEVICE_IRQ_ACK
        | SYSCALL_DMA_CREATE
        | SYSCALL_DMA_MAP
        | SYSCALL_DMA_PHYS
        | SYSCALL_NOTIFICATION_CREATE
        | SYSCALL_NOTIFICATION_SIGNAL
        | SYSCALL_NOTIFICATION_WAIT
        | SYSCALL_SPAWN
        | SYSCALL_SPAWN_CAPS
        | SYSCALL_GETPID
        | SYSCALL_PROCESS_PID
        | SYSCALL_PROCESS_SELF
        | SYSCALL_GETPPID
        | SYSCALL_WAIT
        | SYSCALL_CONSOLE_READ
        | SYSCALL_EXEC
        | SYSCALL_SHARED_CREATE
        | SYSCALL_SHARED_MAP
        | SYSCALL_ANON_MAP
        | SYSCALL_ANON_UNMAP
        | SYSCALL_ANON_PROTECT
        | SYSCALL_CLOCK
        | SYSCALL_SLEEP_UNTIL
        | SYSCALL_COUNTER
        | SYSCALL_COUNTER_FREQ
        | SYSCALL_UPCALL_ARM
        | SYSCALL_UPCALL_SIGNAL
        | SYSCALL_UPCALL_RETURN
        | SYSCALL_THREAD_CREATE
        | SYSCALL_THREAD_EXIT
        | SYSCALL_THREAD_TLS_SET
        | SYSCALL_THREAD_TLS_GET => {
            let process = match crate::sched::current_process() {
                Some(process) => process,
                None => return Some(Error::NotFound.as_wire()),
            };
            dispatch_for_process(process, number, args)
        }
        _ => None,
    }
}

#[cfg(feature = "task-smoke")]
pub fn self_test() {
    let process = match crate::process::create_process() {
        Some(process) => process,
        None => panic!("capax: capability self-test: no process slot"),
    };
    let created = match dispatch_for_process(process, SYSCALL_ENDPOINT_CREATE, [0; 6]) {
        Some(value) => value,
        None => panic!("capax: capability self-test: endpoint syscall missing"),
    };
    if created < 0 {
        panic!("capax: capability self-test: endpoint create failed");
    }
    let handle = Handle::from_raw(created as u32);
    if !handle.is_valid() {
        panic!("capax: capability self-test: invalid handle");
    }
    let sent = match Message::with_words(0x1234, &[1, 2, 3]) {
        Some(message) => message,
        None => panic!("capax: IPC self-test: message construction failed"),
    };
    if !matches!(crate::process::endpoint_send(process, handle, sent), Ok(())) {
        panic!("capax: IPC self-test: endpoint send failed");
    }
    let received = match crate::process::endpoint_recv(process, handle) {
        Ok(received) => received,
        Err(_) => panic!("capax: IPC self-test: endpoint receive failed"),
    };
    if received.message() != sent || received.sender_badge() != Badge::NONE {
        panic!("capax: IPC self-test: message/badge mismatch");
    }
    let duplicate_rights = Rights::SEND.union(Rights::RECV).bits() as usize;
    let duplicate = match dispatch_for_process(
        process,
        SYSCALL_CAP_DUP,
        [handle.raw() as usize, duplicate_rights, 0, 0, 0, 0],
    ) {
        Some(value) if value >= 0 => Handle::from_raw(value as u32),
        _ => panic!("capax: capability self-test: duplicate failed"),
    };
    if !duplicate.is_valid() || duplicate == handle {
        panic!("capax: capability self-test: duplicate handle invalid");
    }
    if dispatch_for_process(
        process,
        SYSCALL_CAP_REVOKE,
        [duplicate.raw() as usize, 0, 0, 0, 0, 0],
    ) != Some(0)
    {
        panic!("capax: capability self-test: duplicate revoke failed");
    }
    if dispatch_for_process(
        process,
        SYSCALL_CAP_REVOKE,
        [handle.raw() as usize, 0, 0, 0, 0, 0],
    ) != Some(0)
    {
        panic!("capax: capability self-test: original revoke failed");
    }
    let stale = match dispatch_for_process(
        process,
        SYSCALL_CAP_REVOKE,
        [handle.raw() as usize, 0, 0, 0, 0, 0],
    ) {
        Some(value) => value,
        None => panic!("capax: capability self-test: stale revoke missing"),
    };
    if Error::from_wire(stale) != Some(Error::StaleHandle) {
        panic!("capax: capability self-test: stale handle was accepted");
    }

    let frames_before_shared = crate::memory::free_frame_count();
    let shared = match crate::process::create_shared_memory(process, 1) {
        Ok(handle) => handle,
        Err(error) => panic!("capax: shared-memory self-test: create failed: {:?}", error),
    };
    if !matches!(crate::process::revoke_cap(process, shared), Ok(())) {
        panic!("capax: shared-memory self-test: revoke failed");
    }
    if crate::memory::free_frame_count() != frames_before_shared {
        panic!("capax: shared-memory self-test: frames leaked");
    }

    let notification = match crate::process::create_notification(process) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: IPC self-test: notification create failed"),
    };
    if !matches!(
        crate::process::notification_signal(process, notification, 0b101),
        Ok(0b101)
    ) {
        panic!("capax: IPC self-test: notification signal failed");
    }
    if !matches!(
        crate::process::notification_take(process, notification, 0b101),
        Ok(0b101)
    ) {
        panic!("capax: IPC self-test: notification take failed");
    }
    if !matches!(
        crate::process::notification_take(process, notification, 0b101),
        Err(Error::WouldBlock)
    ) {
        panic!("capax: IPC self-test: empty notification did not block");
    }
    if !matches!(crate::process::revoke_cap(process, notification), Ok(())) {
        panic!("capax: IPC self-test: notification revoke failed");
    }

    // Capability transport: move a notification capability through an
    // endpoint, use the installed handle, and verify normal receive refuses a
    // capability-bearing message. Then verify endpoint teardown releases a
    // queued shared-memory capability and its frame.
    let transfer_endpoint = match crate::process::create_endpoint(process) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: capability-transfer self-test: endpoint create failed"),
    };
    let transfer_note = match crate::process::create_notification(process) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: capability-transfer self-test: notification create failed"),
    };
    let moved_note = match crate::process::duplicate_cap(
        process,
        transfer_note,
        Rights::WAIT.union(Rights::SIGNAL).union(Rights::TRANSFER),
    ) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: capability-transfer self-test: duplicate failed"),
    };
    let transfer_message = Message::new(0x5151);
    if !matches!(
        crate::process::endpoint_send_cap_blockable(
            process,
            transfer_endpoint,
            transfer_message,
            moved_note,
            false,
        ),
        Ok(Blockable::Ready(()))
    ) {
        panic!("capax: capability-transfer self-test: send failed");
    }
    if !matches!(
        crate::process::endpoint_recv(process, transfer_endpoint),
        Err(Error::NotSupported)
    ) {
        panic!("capax: capability-transfer self-test: normal receive accepted a capability");
    }
    let (received, received_cap) =
        match crate::process::endpoint_recv_cap_blockable(process, transfer_endpoint, false) {
            Ok(Blockable::Ready(pair)) => pair,
            _ => panic!("capax: capability-transfer self-test: receive failed"),
        };
    if received.message() != transfer_message || received.sender_badge() != Badge::NONE {
        panic!("capax: capability-transfer self-test: message/badge mismatch");
    }
    let received_cap = match received_cap {
        Some(handle) if handle.is_valid() => handle,
        _ => panic!("capax: capability-transfer self-test: no installed handle"),
    };
    if !matches!(
        crate::process::notification_signal(process, received_cap, 0b101),
        Ok(0b101)
    ) {
        panic!("capax: capability-transfer self-test: transferred signal failed");
    }
    if !matches!(
        crate::process::notification_take(process, received_cap, 0b101),
        Ok(0b101)
    ) {
        panic!("capax: capability-transfer self-test: transferred wait failed");
    }
    if !matches!(
        crate::process::endpoint_send_cap_blockable(
            process,
            transfer_endpoint,
            Message::new(1),
            transfer_endpoint,
            false,
        ),
        Err(Error::InvalidArgument)
    ) {
        panic!("capax: capability-transfer self-test: self-transfer was accepted");
    }
    if !matches!(
        crate::process::endpoint_send(process, transfer_endpoint, Message::new(0x5152)),
        Ok(())
    ) {
        panic!("capax: capability-transfer self-test: plain send failed");
    }
    let (plain, no_cap) =
        match crate::process::endpoint_recv_cap_blockable(process, transfer_endpoint, false) {
            Ok(Blockable::Ready(pair)) => pair,
            _ => panic!("capax: capability-transfer self-test: plain receive failed"),
        };
    if plain.message().tag != 0x5152 || no_cap.is_some() {
        panic!("capax: capability-transfer self-test: plain message metadata mismatch");
    }
    for handle in [received_cap, transfer_note, transfer_endpoint] {
        if !matches!(crate::process::revoke_cap(process, handle), Ok(())) {
            panic!("capax: capability-transfer self-test: revoke failed");
        }
    }

    let frames_before = crate::memory::free_frame_count();
    let cleanup_endpoint = match crate::process::create_endpoint(process) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: capability-transfer self-test: cleanup endpoint failed"),
    };
    let cleanup_shared = match crate::process::create_shared_memory(process, 1) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: capability-transfer self-test: shared create failed"),
    };
    let frames_with_shared = crate::memory::free_frame_count();
    let cleanup_moved = match crate::process::duplicate_cap(
        process,
        cleanup_shared,
        Rights::MAP
            .union(Rights::READ)
            .union(Rights::WRITE)
            .union(Rights::TRANSFER),
    ) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: capability-transfer self-test: shared duplicate failed"),
    };
    if !matches!(
        crate::process::endpoint_send_cap_blockable(
            process,
            cleanup_endpoint,
            Message::new(0x5252),
            cleanup_moved,
            false,
        ),
        Ok(Blockable::Ready(()))
    ) {
        panic!("capax: capability-transfer self-test: queued shared send failed");
    }
    if !matches!(crate::process::revoke_cap(process, cleanup_shared), Ok(())) {
        panic!("capax: capability-transfer self-test: shared revoke failed");
    }
    if crate::memory::free_frame_count() != frames_with_shared {
        panic!("capax: capability-transfer self-test: queued frame released early");
    }
    if !matches!(
        crate::process::revoke_cap(process, cleanup_endpoint),
        Ok(())
    ) {
        panic!("capax: capability-transfer self-test: cleanup endpoint revoke failed");
    }
    if crate::memory::free_frame_count() != frames_before {
        panic!("capax: capability-transfer self-test: queued frame leaked");
    }

    // DeviceDirectory/Device lifecycle self-test (mapping is exercised in
    // user mode by the init device manager). The BootInfo device table is
    // populated before this self-test; count is zero only on non-DTB targets.
    let directory = match crate::process::create_device_directory(process) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: device self-test: directory create failed"),
    };
    let count = match crate::process::device_count(process, directory) {
        Ok(count) => count,
        Err(_) => panic!("capax: device self-test: count failed"),
    };
    if count > 0 {
        let device = match crate::process::device_claim(process, directory, 0) {
            Ok(handle) => handle,
            Err(_) => panic!("capax: device self-test: claim failed"),
        };
        #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
        {
            if !crate::device_irq::inject_for_test(0) {
                panic!("capax: device irq self-test: injection failed");
            }
            if !matches!(
                crate::process::device_irq_wait(process, device, false),
                Ok(Blockable::Ready(()))
            ) {
                panic!("capax: device irq self-test: pending wait failed");
            }
            if !matches!(crate::process::device_irq_ack(process, device), Ok(())) {
                panic!("capax: device irq self-test: ack failed");
            }
        }
        #[cfg(target_arch = "aarch64")]
        {
            // The scheduler initializes the GIC after the boot self-tests.
            // Initialize the distributor/CPU interface here so the SPI
            // register check exercises real GIC configuration; sched::start
            // reinitializes both before running threads.
            crate::arch::init_distributor();
            crate::arch::init_cpu_interface();
            if !crate::device_irq::test_gic(0, 0) {
                panic!("capax: device irq self-test: GIC configuration failed");
            }
        }
        if !matches!(
            crate::process::device_claim(process, directory, 0),
            Err(Error::AlreadyExists)
        ) {
            panic!("capax: device self-test: duplicate claim was accepted");
        }
        if !matches!(crate::process::revoke_cap(process, device), Ok(())) {
            panic!("capax: device self-test: device revoke failed");
        }
        let second = match crate::process::device_claim(process, directory, 0) {
            Ok(handle) => handle,
            Err(_) => panic!("capax: device self-test: reclaim failed"),
        };
        if !matches!(crate::process::revoke_cap(process, second), Ok(())) {
            panic!("capax: device self-test: second revoke failed");
        }
    }
    if !matches!(crate::process::revoke_cap(process, directory), Ok(())) {
        panic!("capax: device self-test: directory revoke failed");
    }

    let frames_before_dma = crate::memory::free_frame_count();
    let dma = match crate::process::create_dma_buffer(process, 1, 0) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: dma self-test: queue create failed"),
    };
    if crate::memory::free_frame_count() != frames_before_dma - 1 {
        panic!("capax: dma self-test: queue frame count mismatch");
    }
    if !matches!(crate::process::revoke_cap(process, dma), Ok(())) {
        panic!("capax: dma self-test: queue revoke failed");
    }
    if crate::memory::free_frame_count() != frames_before_dma {
        panic!("capax: dma self-test: queue frames leaked");
    }
    let surface = match crate::process::create_dma_buffer(process, 4, DMA_FLAG_SURFACE as usize) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: dma self-test: surface create failed"),
    };
    if !matches!(crate::process::revoke_cap(process, surface), Ok(())) {
        panic!("capax: dma self-test: surface revoke failed");
    }
    if crate::memory::free_frame_count() != frames_before_dma {
        panic!("capax: dma self-test: surface frames leaked");
    }

    let child = match crate::process::create_process() {
        Some(child) => child,
        None => panic!("capax: process self-test: child create failed"),
    };
    let child_handle = match crate::process::attach_process_object(process, child) {
        Ok(handle) => handle,
        Err(_) => panic!("capax: process self-test: process object failed"),
    };
    if !matches!(
        crate::process::wait_child(process, child_handle),
        Err(Error::WouldBlock)
    ) {
        panic!("capax: process self-test: running child did not block");
    }
    if !crate::process::mark_exited(child, 7) {
        panic!("capax: process self-test: child exit failed");
    }
    if !matches!(crate::process::wait_child(process, child_handle), Ok(7)) {
        panic!("capax: process self-test: child exit code mismatch");
    }
    if !matches!(crate::process::revoke_cap(process, child_handle), Ok(())) {
        panic!("capax: process self-test: child handle revoke failed");
    }
    if crate::process::is_active(child) {
        panic!("capax: process self-test: child slot not reclaimed");
    }

    if !crate::process::destroy_process(process) {
        panic!("capax: capability self-test: process destroy failed");
    }
    crate::console::print(format_args!("capax: capability self-test ok\n"));
    crate::console::print(format_args!("capax: ipc self-test ok\n"));
    crate::console::print(format_args!("capax: process self-test ok\n"));
    crate::console::print(format_args!("capax: shared-memory self-test ok\n"));
    crate::console::print(format_args!("capax: capability-transfer self-test ok\n"));
    crate::console::print(format_args!("capax: device self-test ok\n"));
    crate::console::print(format_args!("capax: dma self-test ok\n"));
    #[cfg(target_arch = "aarch64")]
    crate::console::print(format_args!("capax: device irq self-test ok\n"));
}
