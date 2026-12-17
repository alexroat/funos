//! Polled 16550 UART output on COM1. This is the only x86 device the M1 kernel
//! touches and it exists solely for early debug output.

const COM1: u16 = 0x3f8;
const DATA: u16 = COM1;
const IER: u16 = COM1 + 1;
const FCR: u16 = COM1 + 2;
const LCR: u16 = COM1 + 3;
const MCR: u16 = COM1 + 4;
const LSR: u16 = COM1 + 5;

#[inline]
fn outb(port: u16, value: u8) {
    // SAFETY: this is an x86 I/O port write to the legacy COM1 UART present in
    // the QEMU reference platform and in the early-boot debug path.
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

#[inline]
fn inb(port: u16) -> u8 {
    let value: u8;
    // SAFETY: x86 I/O port read of the COM1 line-status register. The port is
    // reserved for early debug console use in this milestone.
    unsafe {
        core::arch::asm!(
            "in al, dx",
            out("al") value,
            in("dx") port,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

pub fn serial_init() {
    outb(IER, 0x00); // disable UART interrupts (polled output only)
    outb(LCR, 0x80); // DLAB on
    outb(DATA, 0x01); // divisor low: 115200 baud
    outb(IER, 0x00); // divisor high
    outb(LCR, 0x03); // 8 data bits, no parity, one stop bit
    outb(FCR, 0xc7); // enable and clear FIFOs
    outb(MCR, 0x0b); // DTR, RTS, OUT2
}

/// Poll COM1. The line-status bit reports a received byte in the FIFO.
#[cfg(feature = "task-smoke")]
pub fn serial_try_read_byte() -> Option<u8> {
    if inb(LSR) & 0x01 == 0 {
        None
    } else {
        Some(inb(DATA))
    }
}

pub fn serial_putc(byte: u8) {
    while inb(LSR) & 0x20 == 0 {
        core::hint::spin_loop();
    }
    outb(DATA, byte);
}

pub fn halt_forever() -> ! {
    loop {
        // SAFETY: hlt stops the CPU until an enabled interrupt or reset; IF is
        // clear in the M1 boot path, so this simply idles with interrupts off.
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack, preserves_flags));
        }
    }
}
