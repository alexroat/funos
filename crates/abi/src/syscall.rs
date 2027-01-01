//! Initial native syscall numbers for M2.3.
//!
//! These are scaffolding for the first user-mode test and are not the final
//! POSIX/native service API. Register conventions are documented in ADR-0011:
//! x86 uses `int 0x80` (RAX/EAX number), ARM uses `svc #0` (X8/R7 number).

/// Write bytes to a debug descriptor. Initial implementation supports fd 1
/// (the serial debug console) only.
pub const SYSCALL_WRITE: u32 = 1;

/// Terminate the calling user process. Never returns to user mode.
pub const SYSCALL_EXIT: u32 = 2;

/// M3.2 native capability/IPC syscalls. Results use the signed-word convention
/// (`Error::as_wire()` for negative errors, non-negative success values).
/// Handles reserve bit 31 so a handle returned directly is non-negative on
/// 32-bit targets.
pub const SYSCALL_ENDPOINT_CREATE: u32 = 0x10;
pub const SYSCALL_CAP_DUP: u32 = 0x11;
pub const SYSCALL_CAP_REVOKE: u32 = 0x12;
pub const SYSCALL_ENDPOINT_SEND: u32 = 0x13;
pub const SYSCALL_ENDPOINT_RECV: u32 = 0x14;
pub const SYSCALL_SPAWN: u32 = 0x15;
/// Spawn with up to eight initial capabilities supplied as a user array.
pub const SYSCALL_SPAWN_CAPS: u32 = 0x29;
/// Clone the current user address space/context; parent gets a process handle,
/// child returns 0. Arm64 bring-up; no POSIX PID policy in the kernel.
pub const SYSCALL_FORK: u32 = 0x2a;
/// Return the calling process's native id, or resolve a process handle to one.
pub const SYSCALL_GETPID: u32 = 0x2b;
pub const SYSCALL_PROCESS_PID: u32 = 0x2c;
pub const SYSCALL_GETPPID: u32 = 0x2d;
/// Monotonic 100 Hz kernel ticks since boot. A mechanism, not a wall clock.
pub const SYSCALL_CLOCK: u32 = 0x2e;
/// Block until an absolute monotonic 100 Hz tick, then return via retry.
/// This is a sleep mechanism; POSIX timer policy lives in user space.
pub const SYSCALL_SLEEP_UNTIL: u32 = 0x2f;
/// Monotonic high-resolution counter (model/architecture defined).
pub const SYSCALL_COUNTER: u32 = 0x30;
/// Frequency of SYSCALL_COUNTER in ticks per second, or 0 if unavailable.
pub const SYSCALL_COUNTER_FREQ: u32 = 0x31;
/// Arm/update the current process's generic user upcall vector.
pub const SYSCALL_UPCALL_ARM: u32 = 0x32;
/// Set pending generic upcall bits on a process handle with SIGNAL right.
pub const SYSCALL_UPCALL_SIGNAL: u32 = 0x33;
/// Restore the user context interrupted by the active upcall (user stub).
pub const SYSCALL_UPCALL_RETURN: u32 = 0x34;
/// Return a capability to the calling process's own process object.
pub const SYSCALL_PROCESS_SELF: u32 = 0x35;
/// Create another user thread in the current process/address space.
pub const SYSCALL_THREAD_CREATE: u32 = 0x36;
/// Terminate only the calling user thread (process exits if it was the last).
pub const SYSCALL_THREAD_EXIT: u32 = 0x37;
/// Set the calling thread's TLS/thread pointer.
pub const SYSCALL_THREAD_TLS_SET: u32 = 0x38;
/// Return the calling thread's TLS/thread pointer.
pub const SYSCALL_THREAD_TLS_GET: u32 = 0x39;
/// Map append-only zeroed anonymous pages into the current user address space.
pub const SYSCALL_ANON_MAP: u32 = 0x3a;
/// Unmap a page-aligned range of anonymous pages from the current process.
pub const SYSCALL_ANON_UNMAP: u32 = 0x3b;
/// Change read/write protection of mapped anonymous pages.
pub const SYSCALL_ANON_PROTECT: u32 = 0x3c;
/// Replace the current image with an ELF image held in a user buffer.
/// Arguments: image pointer, image length, optional argv endpoint handle.
pub const SYSCALL_EXEC_IMAGE: u32 = 0x3d;
pub const SYSCALL_WAIT: u32 = 0x16;
pub const SYSCALL_CONSOLE_READ: u32 = 0x17;
pub const SYSCALL_EXEC: u32 = 0x18;
pub const SYSCALL_SHARED_CREATE: u32 = 0x19;
pub const SYSCALL_SHARED_MAP: u32 = 0x1a;
pub const SYSCALL_ENDPOINT_SEND_CAP: u32 = 0x1b;
pub const SYSCALL_ENDPOINT_RECV_CAP: u32 = 0x1c;
pub const SYSCALL_DEVICE_COUNT: u32 = 0x1d;
pub const SYSCALL_DEVICE_CLAIM: u32 = 0x1e;
pub const SYSCALL_DEVICE_MAP: u32 = 0x1f;
pub const SYSCALL_DMA_CREATE: u32 = 0x23;
pub const SYSCALL_DMA_MAP: u32 = 0x24;
pub const SYSCALL_DMA_PHYS: u32 = 0x25;
/// DMA create flag: allocate/map the buffer in the surface window.
pub const DMA_FLAG_SURFACE: u32 = 1;
pub const SYSCALL_DEVICE_IRQ_WAIT: u32 = 0x26;
pub const SYSCALL_DEVICE_IRQ_ACK: u32 = 0x27;
pub const SYSCALL_DEVICE_INFO: u32 = 0x28;
pub const SYSCALL_NOTIFICATION_CREATE: u32 = 0x20;
pub const SYSCALL_NOTIFICATION_SIGNAL: u32 = 0x21;
pub const SYSCALL_NOTIFICATION_WAIT: u32 = 0x22;

/// Legacy M2.3 error marker. Negative return values are errors; this constant
/// is the `-1` result in two's complement. M3 syscalls migrate to
/// `Error::as_wire()` and the native error taxonomy.
pub const SYSCALL_ERROR: u64 = u64::MAX;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syscall_numbers_are_distinct() {
        let numbers = [
            SYSCALL_WRITE,
            SYSCALL_EXIT,
            SYSCALL_ENDPOINT_CREATE,
            SYSCALL_CAP_DUP,
            SYSCALL_CAP_REVOKE,
            SYSCALL_ENDPOINT_SEND,
            SYSCALL_ENDPOINT_RECV,
            SYSCALL_SPAWN,
            SYSCALL_SPAWN_CAPS,
            SYSCALL_FORK,
            SYSCALL_GETPID,
            SYSCALL_PROCESS_PID,
            SYSCALL_GETPPID,
            SYSCALL_CLOCK,
            SYSCALL_SLEEP_UNTIL,
            SYSCALL_COUNTER,
            SYSCALL_COUNTER_FREQ,
            SYSCALL_UPCALL_ARM,
            SYSCALL_UPCALL_SIGNAL,
            SYSCALL_UPCALL_RETURN,
            SYSCALL_PROCESS_SELF,
            SYSCALL_THREAD_CREATE,
            SYSCALL_THREAD_EXIT,
            SYSCALL_THREAD_TLS_SET,
            SYSCALL_THREAD_TLS_GET,
            SYSCALL_WAIT,
            SYSCALL_CONSOLE_READ,
            SYSCALL_EXEC,
            SYSCALL_EXEC_IMAGE,
            SYSCALL_SHARED_CREATE,
            SYSCALL_SHARED_MAP,
            SYSCALL_ENDPOINT_SEND_CAP,
            SYSCALL_ENDPOINT_RECV_CAP,
            SYSCALL_DEVICE_COUNT,
            SYSCALL_DEVICE_CLAIM,
            SYSCALL_DEVICE_MAP,
            SYSCALL_DMA_CREATE,
            SYSCALL_DMA_MAP,
            SYSCALL_DMA_PHYS,
            SYSCALL_DEVICE_IRQ_WAIT,
            SYSCALL_DEVICE_IRQ_ACK,
            SYSCALL_DEVICE_INFO,
            SYSCALL_NOTIFICATION_CREATE,
            SYSCALL_NOTIFICATION_SIGNAL,
            SYSCALL_NOTIFICATION_WAIT,
        ];
        for (index, number) in numbers.iter().enumerate() {
            assert_ne!(*number, 0);
            for other in numbers.iter().skip(index + 1) {
                assert_ne!(number, other);
            }
        }
    }

    #[test]
    fn error_is_negative_one() {
        assert_eq!(SYSCALL_ERROR, u64::MAX);
        assert_eq!(SYSCALL_ERROR as i64, -1);
    }
}
