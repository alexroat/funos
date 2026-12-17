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
use funos_abi::{
    Badge, Error, Handle, Message, Rights, SysResult, SYSCALL_CAP_DUP, SYSCALL_CAP_REVOKE,
    SYSCALL_CONSOLE_READ, SYSCALL_ENDPOINT_CREATE, SYSCALL_ENDPOINT_RECV, SYSCALL_ENDPOINT_SEND,
    SYSCALL_EXEC, SYSCALL_NOTIFICATION_CREATE, SYSCALL_NOTIFICATION_SIGNAL,
    SYSCALL_NOTIFICATION_WAIT, SYSCALL_SHARED_CREATE, SYSCALL_SHARED_MAP, SYSCALL_SPAWN,
    SYSCALL_WAIT,
};

/// Internal sentinel, never part of the user ABI.
pub const SYSCALL_BLOCKED: isize = isize::MIN;

/// Blocking waits are arm64-first in M3; other targets preserve nonblocking
/// syscall semantics while their user IPC stories remain bring-up only.
fn blocking_requested(flag: usize) -> bool {
    #[cfg(target_arch = "aarch64")]
    {
        flag & 1 != 0
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        let _ = flag;
        false
    }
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
    handle_result(crate::process::spawn_child(
        process,
        &name[..length],
        cap0,
        cap1,
    ))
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
        SYSCALL_WAIT => Some(wait(process, args)),
        SYSCALL_CONSOLE_READ => Some(console_read()),
        SYSCALL_EXEC => Some(Error::NotSupported.as_wire()),
        SYSCALL_SHARED_CREATE => Some(shared_create(process, args)),
        SYSCALL_SHARED_MAP => Some(shared_map(process, args)),
        _ => None,
    }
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
        | SYSCALL_NOTIFICATION_CREATE
        | SYSCALL_NOTIFICATION_SIGNAL
        | SYSCALL_NOTIFICATION_WAIT
        | SYSCALL_SPAWN
        | SYSCALL_WAIT
        | SYSCALL_CONSOLE_READ
        | SYSCALL_EXEC
        | SYSCALL_SHARED_CREATE
        | SYSCALL_SHARED_MAP => {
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
        None => panic!("funos: capability self-test: no process slot"),
    };
    let created = match dispatch_for_process(process, SYSCALL_ENDPOINT_CREATE, [0; 6]) {
        Some(value) => value,
        None => panic!("funos: capability self-test: endpoint syscall missing"),
    };
    if created < 0 {
        panic!("funos: capability self-test: endpoint create failed");
    }
    let handle = Handle::from_raw(created as u32);
    if !handle.is_valid() {
        panic!("funos: capability self-test: invalid handle");
    }
    let sent = match Message::with_words(0x1234, &[1, 2, 3]) {
        Some(message) => message,
        None => panic!("funos: IPC self-test: message construction failed"),
    };
    if !matches!(crate::process::endpoint_send(process, handle, sent), Ok(())) {
        panic!("funos: IPC self-test: endpoint send failed");
    }
    let received = match crate::process::endpoint_recv(process, handle) {
        Ok(received) => received,
        Err(_) => panic!("funos: IPC self-test: endpoint receive failed"),
    };
    if received.message() != sent || received.sender_badge() != Badge::NONE {
        panic!("funos: IPC self-test: message/badge mismatch");
    }
    let duplicate_rights = Rights::SEND.union(Rights::RECV).bits() as usize;
    let duplicate = match dispatch_for_process(
        process,
        SYSCALL_CAP_DUP,
        [handle.raw() as usize, duplicate_rights, 0, 0, 0, 0],
    ) {
        Some(value) if value >= 0 => Handle::from_raw(value as u32),
        _ => panic!("funos: capability self-test: duplicate failed"),
    };
    if !duplicate.is_valid() || duplicate == handle {
        panic!("funos: capability self-test: duplicate handle invalid");
    }
    if dispatch_for_process(
        process,
        SYSCALL_CAP_REVOKE,
        [duplicate.raw() as usize, 0, 0, 0, 0, 0],
    ) != Some(0)
    {
        panic!("funos: capability self-test: duplicate revoke failed");
    }
    if dispatch_for_process(
        process,
        SYSCALL_CAP_REVOKE,
        [handle.raw() as usize, 0, 0, 0, 0, 0],
    ) != Some(0)
    {
        panic!("funos: capability self-test: original revoke failed");
    }
    let stale = match dispatch_for_process(
        process,
        SYSCALL_CAP_REVOKE,
        [handle.raw() as usize, 0, 0, 0, 0, 0],
    ) {
        Some(value) => value,
        None => panic!("funos: capability self-test: stale revoke missing"),
    };
    if Error::from_wire(stale) != Some(Error::StaleHandle) {
        panic!("funos: capability self-test: stale handle was accepted");
    }

    let frames_before_shared = crate::memory::free_frame_count();
    let shared = match crate::process::create_shared_memory(process, 1) {
        Ok(handle) => handle,
        Err(_) => panic!("funos: shared-memory self-test: create failed"),
    };
    if !matches!(crate::process::revoke_cap(process, shared), Ok(())) {
        panic!("funos: shared-memory self-test: revoke failed");
    }
    if crate::memory::free_frame_count() != frames_before_shared {
        panic!("funos: shared-memory self-test: frames leaked");
    }

    let notification = match crate::process::create_notification(process) {
        Ok(handle) => handle,
        Err(_) => panic!("funos: IPC self-test: notification create failed"),
    };
    if !matches!(
        crate::process::notification_signal(process, notification, 0b101),
        Ok(0b101)
    ) {
        panic!("funos: IPC self-test: notification signal failed");
    }
    if !matches!(
        crate::process::notification_take(process, notification, 0b101),
        Ok(0b101)
    ) {
        panic!("funos: IPC self-test: notification take failed");
    }
    if !matches!(
        crate::process::notification_take(process, notification, 0b101),
        Err(Error::WouldBlock)
    ) {
        panic!("funos: IPC self-test: empty notification did not block");
    }
    if !matches!(crate::process::revoke_cap(process, notification), Ok(())) {
        panic!("funos: IPC self-test: notification revoke failed");
    }

    let child = match crate::process::create_process() {
        Some(child) => child,
        None => panic!("funos: process self-test: child create failed"),
    };
    let child_handle = match crate::process::attach_process_object(process, child) {
        Ok(handle) => handle,
        Err(_) => panic!("funos: process self-test: process object failed"),
    };
    if !matches!(
        crate::process::wait_child(process, child_handle),
        Err(Error::WouldBlock)
    ) {
        panic!("funos: process self-test: running child did not block");
    }
    if !crate::process::mark_exited(child, 7) {
        panic!("funos: process self-test: child exit failed");
    }
    if !matches!(crate::process::wait_child(process, child_handle), Ok(7)) {
        panic!("funos: process self-test: child exit code mismatch");
    }
    if !matches!(crate::process::revoke_cap(process, child_handle), Ok(())) {
        panic!("funos: process self-test: child handle revoke failed");
    }
    if crate::process::is_active(child) {
        panic!("funos: process self-test: child slot not reclaimed");
    }

    if !crate::process::destroy_process(process) {
        panic!("funos: capability self-test: process destroy failed");
    }
    crate::console::print(format_args!("funos: capability self-test ok\n"));
    crate::console::print(format_args!("funos: ipc self-test ok\n"));
    crate::console::print(format_args!("funos: process self-test ok\n"));
    crate::console::print(format_args!("funos: shared-memory self-test ok\n"));
}
