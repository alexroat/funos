//! M3.3b2 init ELF: spawns the static `child` image from the initrd, waits for
//! its exit status through a process capability, revokes the handle, and exits
//! with code 42.

#![no_std]
#![no_main]

static HELLO: &[u8] = b"funos-init: hello\n";
static SPAWNED: &[u8] = b"funos-init: spawned child\n";
static CHILD_EXIT: &[u8] = b"funos-init: child exit=7\n";
static CHILD_NAME: &[u8] = b"child";
static UNEXPECTED: &[u8] = b"funos-init: unexpected status\n";
static SPAWN_FAILED: &[u8] = b"funos-init: spawn failed\n";

const SYSCALL_WRITE: u64 = 1;
const SYSCALL_EXIT: u64 = 2;
const SYSCALL_CAP_REVOKE: u64 = 0x12;
const SYSCALL_SPAWN: u64 = 0x15;
const SYSCALL_WAIT: u64 = 0x16;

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

#[inline(always)]
unsafe fn write(bytes: &[u8]) {
    syscall3(SYSCALL_WRITE, 1, bytes.as_ptr() as u64, bytes.len() as u64);
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    // SAFETY: native write/exit/spawn/wait/revoke syscalls are the M3 ABI.
    unsafe {
        write(HELLO);
        let handle = syscall3(
            SYSCALL_SPAWN,
            CHILD_NAME.as_ptr() as u64,
            CHILD_NAME.len() as u64,
            0,
        );
        if (handle as i64) < 0 {
            write(SPAWN_FAILED);
            syscall3(SYSCALL_EXIT, 1, 0, 0);
        }
        write(SPAWNED);
        loop {
            let status = syscall3(SYSCALL_WAIT, handle, 0, 0);
            if (status as i64) >= 0 {
                if status == 7 {
                    write(CHILD_EXIT);
                    syscall3(SYSCALL_CAP_REVOKE, handle, 0, 0);
                    syscall3(SYSCALL_EXIT, 42, 0, 0);
                }
                write(UNEXPECTED);
                syscall3(SYSCALL_EXIT, 3, 0, 0);
            }
            // Error::WouldBlock is -8; keep polling until the child exits.
            if (status as i64) != -8 {
                write(UNEXPECTED);
                syscall3(SYSCALL_EXIT, 4, 0, 0);
            }
        }
    }
}
