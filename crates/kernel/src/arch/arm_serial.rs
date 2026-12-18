//! Polled ARM serial output.
//!
//! QEMU virt arm64 uses the PL011. The Allwinner H3 (arm32) and H618 (arm64)
//! board targets use their 16550-compatible UART0. All drivers are deliberately
//! polled early-console drivers.

#[cfg(any(
    all(target_arch = "arm", feature = "board-h3"),
    all(target_arch = "aarch64", feature = "board-h618")
))]
mod allwinner_uart {
    const UART0_BASE: usize = crate::platform::board::UART0_BASE;

    const RBR_THR: usize = 0x00;
    const IER: usize = 0x04;
    const FCR: usize = 0x08;
    const LCR: usize = 0x0c;
    const LSR: usize = 0x14;

    #[cfg(feature = "task-smoke")]
    const LSR_DR: u32 = 1 << 0;
    const LSR_THRE: u32 = 1 << 5;

    fn read_reg(offset: usize) -> u32 {
        let ptr = (UART0_BASE + offset) as *const u32;
        // SAFETY: H3 UART0 is a fixed memory-mapped device and these are
        // documented 16550-compatible registers.
        unsafe { ptr.read_volatile() }
    }

    fn write_reg(offset: usize, value: u32) {
        let ptr = (UART0_BASE + offset) as *mut u32;
        // SAFETY: same MMIO contract as read_reg.
        unsafe { ptr.write_volatile(value) };
    }

    pub fn serial_init() {
        write_reg(IER, 0);
        write_reg(LCR, 0x03); // 8N1
        write_reg(FCR, 0x07); // enable and clear FIFOs
    }

    /// Poll the H3 UART0 receive register. Returns None when the FIFO is empty.
    #[cfg(feature = "task-smoke")]
    pub fn serial_try_read_byte() -> Option<u8> {
        if read_reg(LSR) & LSR_DR == 0 {
            None
        } else {
            Some((read_reg(RBR_THR) & 0xff) as u8)
        }
    }

    pub fn serial_putc(byte: u8) {
        while read_reg(LSR) & LSR_THRE == 0 {
            core::hint::spin_loop();
        }
        write_reg(RBR_THR, byte as u32);
    }
}

#[cfg(all(
    feature = "task-smoke",
    any(
        all(target_arch = "arm", feature = "board-h3"),
        all(target_arch = "aarch64", feature = "board-h618")
    )
))]
pub use allwinner_uart::serial_try_read_byte;
#[cfg(any(
    all(target_arch = "arm", feature = "board-h3"),
    all(target_arch = "aarch64", feature = "board-h618")
))]
pub use allwinner_uart::{serial_init, serial_putc};

#[cfg(not(any(
    all(target_arch = "arm", feature = "board-h3"),
    all(target_arch = "aarch64", feature = "board-h618")
)))]
mod pl011 {
    const UART0_BASE: usize = crate::platform::board::UART0_BASE;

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
        // SAFETY: the PL011 UART is a fixed memory-mapped device on the QEMU
        // virt platform. Volatile access is required.
        unsafe { ptr.read_volatile() }
    }

    #[inline]
    fn write_reg(offset: usize, value: u32) {
        let ptr = (UART0_BASE + offset) as *mut u32;
        // SAFETY: same MMIO contract as read_reg.
        unsafe { ptr.write_volatile(value) };
    }

    pub fn serial_init() {
        write_reg(UARTCR, 0);
        write_reg(UARTICR, 0x7ff);
        write_reg(UARTIBRD, 13);
        write_reg(UARTFBRD, 1);
        write_reg(UARTLCR_H, 0x70);
        write_reg(UARTCR, 0x301);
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
}

#[cfg(all(
    not(any(
        all(target_arch = "arm", feature = "board-h3"),
        all(target_arch = "aarch64", feature = "board-h618")
    )),
    feature = "task-smoke"
))]
pub use pl011::serial_try_read_byte;
#[cfg(not(any(
    all(target_arch = "arm", feature = "board-h3"),
    all(target_arch = "aarch64", feature = "board-h618")
)))]
pub use pl011::{serial_init, serial_putc};

pub fn halt_forever() -> ! {
    loop {
        // SAFETY: WFI is the architectural idle instruction. Interrupts are
        // masked in M1, so this parks the CPU without a busy loop.
        unsafe {
            core::arch::asm!("wfi", options(nomem, nostack, preserves_flags));
        }
    }
}
