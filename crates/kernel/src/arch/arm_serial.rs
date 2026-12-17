//! Polled ARM PL011 UART output on the QEMU virt serial port.
//!
//! The MMIO window is specified by the virt platform and is the only device the
//! M1 kernel touches on ARM. A real platform port will obtain this from the
//! device tree or platform description in a later milestone.

const UART0_BASE: usize = crate::platform::qemu_virt::UART0_BASE;

const UARTDR: usize = 0x00;
const UARTFR: usize = 0x18;
const UARTIBRD: usize = 0x24;
const UARTFBRD: usize = 0x28;
const UARTLCR_H: usize = 0x2c;
const UARTCR: usize = 0x30;
const UARTICR: usize = 0x44;

const FR_TXFF: u32 = 1 << 5;
#[cfg(feature = "task-smoke")]
const FR_RXFE: u32 = 1 << 4;

#[inline]
fn read_reg(offset: usize) -> u32 {
    let ptr = (UART0_BASE + offset) as *const u32;
    // SAFETY: the PL011 UART is a memory-mapped device on the QEMU virt
    // platform at a fixed architected address. Volatile access is required;
    // the register value is not ordinary memory.
    unsafe { ptr.read_volatile() }
}

#[inline]
fn write_reg(offset: usize, value: u32) {
    let ptr = (UART0_BASE + offset) as *mut u32;
    // SAFETY: same MMIO contract as `read_reg`; this writes a documented PL011
    // register and must not be optimized away.
    unsafe { ptr.write_volatile(value) };
}

pub fn serial_init() {
    write_reg(UARTCR, 0); // disable UART
    write_reg(UARTICR, 0x7ff); // clear all interrupts
    write_reg(UARTIBRD, 13); // 115200 baud from the 24 MHz UART clock
    write_reg(UARTFBRD, 1);
    write_reg(UARTLCR_H, 0x70); // 8N1, enable FIFOs
    write_reg(UARTCR, 0x301); // UART enable, TX enable
}

/// Poll the PL011 receive FIFO. Returns None when no byte is available.
#[cfg(feature = "task-smoke")]
pub fn serial_try_read_byte() -> Option<u8> {
    if read_reg(UARTFR) & FR_RXFE != 0 {
        None
    } else {
        Some((read_reg(UARTDR) & 0xff) as u8)
    }
}

pub fn serial_putc(byte: u8) {
    while read_reg(UARTFR) & FR_TXFF != 0 {
        core::hint::spin_loop();
    }
    write_reg(UARTDR, byte as u32);
}

pub fn halt_forever() -> ! {
    loop {
        // SAFETY: WFI is the architectural idle instruction. Interrupts are
        // masked in M1, so this parks the CPU without a busy loop.
        unsafe {
            core::arch::asm!("wfi", options(nomem, nostack, preserves_flags));
        }
    }
}
