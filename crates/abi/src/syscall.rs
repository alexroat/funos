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

/// First error value used by the M2.3 syscall stubs. Negative return values
/// are errors; this constant is the `-1` result in two's complement.
pub const SYSCALL_ERROR: u64 = u64::MAX;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syscall_numbers_are_distinct() {
        assert_ne!(SYSCALL_WRITE, SYSCALL_EXIT);
        assert_ne!(SYSCALL_WRITE, 0);
        assert_ne!(SYSCALL_EXIT, 0);
    }

    #[test]
    fn error_is_negative_one() {
        assert_eq!(SYSCALL_ERROR, u64::MAX);
        assert_eq!(SYSCALL_ERROR as i64, -1);
    }
}
