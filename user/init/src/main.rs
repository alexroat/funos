//! Minimal M3 init ELF payload: writes one line through the native write
//! syscall and exits with code 42. It is loaded by the static ELF loader from
//! the arm64 initrd boot module.

#![no_std]
#![no_main]

static MESSAGE: [u8; 18] = *b"funos-init: hello\n";

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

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

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    // SAFETY: the native write/exit syscalls are the M2/M3 user ABI.
    unsafe {
        syscall3(
            1,
            1,
            MESSAGE.as_ptr() as u64,
            MESSAGE.len() as u64,
        );
        syscall3(2, 42, 0, 0);
    }
    loop {}
}
