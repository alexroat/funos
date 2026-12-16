//! Formatting helpers for the early serial console.
//!
//! M1 is single-threaded and polled. A lock and buffered output are introduced
//! with the first multi-threaded kernel console; the boot console does not
//! allocate and does not use a heap.

use core::fmt;
use core::fmt::Write;

pub struct Writer;

impl fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for byte in s.bytes() {
            crate::arch::serial_putc(byte);
        }
        Ok(())
    }
}

pub fn print(args: fmt::Arguments<'_>) {
    // Serial errors are intentionally swallowed: there is no recovery path if
    // the early debug UART is absent, and the kernel must still boot.
    let _ = Writer.write_fmt(args);
}

/// Write raw bytes to the debug console (used by the initial user `write`
/// syscall after the bytes have been validated as user-accessible).
#[cfg(feature = "user-smoke")]
pub fn write_bytes(bytes: &[u8]) {
    for &byte in bytes {
        crate::arch::serial_putc(byte);
    }
}
