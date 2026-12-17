//! Minimal native funos text shell.
//!
//! Console I/O is provided by the console service through two bootstrapped
//! endpoints. The shell line-edits input, runs built-ins, and can spawn a
//! static image from the initrd and collect its exit status.

#![no_std]
#![no_main]

use funos_runtime as rt;

static HELP: &[u8] = b"commands: help, echo <text>, run <image>, exec <image>, exit\n";
static UNKNOWN: &[u8] = b"unknown command\n";
static BAD_NAME: &[u8] = b"bad image name\n";
static EXEC_FAILED: &[u8] = b"exec failed\n";
static SPAWN_FAILED: &[u8] = b"spawn failed\n";
static WAIT_FAILED: &[u8] = b"wait failed\n";

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

fn send_output(mut bytes: &[u8]) {
    while !bytes.is_empty() {
        let length = if bytes.len() > 52 { 52 } else { bytes.len() };
        let message = match rt::output_message(&bytes[..length]) {
            Some(message) => message,
            None => return,
        };
        loop {
            match rt::endpoint_send_blocking(rt::BOOTSTRAP_CAP0, &message) {
                Ok(()) => break,
                Err(rt::ERROR_WOULD_BLOCK) => continue,
                Err(_) => return,
            }
        }
        bytes = &bytes[length..];
    }
}

fn send_decimal(mut value: u32) {
    let mut buffer = [0u8; 10];
    let mut index = buffer.len();
    loop {
        index -= 1;
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    send_output(&buffer[index..]);
}

fn read_byte() -> u8 {
    loop {
        if let Ok(message) = rt::endpoint_recv_blocking(rt::BOOTSTRAP_CAP1) {
            if let Some(byte) = rt::input_byte(&message) {
                return byte;
            }
        }
    }
}

fn wait_for_exit(handle: u32) -> u32 {
    loop {
        match rt::wait_blocking(handle) {
            Ok(code) => return code,
            Err(rt::ERROR_WOULD_BLOCK) => continue,
            Err(_) => return 0xffff_ffff,
        }
    }
}

fn run_image(name: &[u8]) {
    if name.is_empty() || name.len() > 16 {
        send_output(BAD_NAME);
        return;
    }
    let handle = match rt::spawn(name, rt::BOOTSTRAP_CAP0, rt::BOOTSTRAP_CAP1) {
        Ok(handle) => handle,
        Err(_) => {
            send_output(SPAWN_FAILED);
            return;
        }
    };
    let status = wait_for_exit(handle);
    if status == 0xffff_ffff {
        send_output(WAIT_FAILED);
    } else {
        send_output(b"exit ");
        send_decimal(status);
        send_output(b"\n");
    }
    let _ = rt::cap_revoke(handle);
}

fn execute(line: &[u8]) {
    let mut start = 0usize;
    while start < line.len() && line[start] == b' ' {
        start += 1;
    }
    let mut end = line.len();
    while end > start && line[end - 1] == b' ' {
        end -= 1;
    }
    let line = &line[start..end];
    if line.is_empty() {
        return;
    }
    if line == b"help" {
        send_output(HELP);
    } else if let Some(text) = line.strip_prefix(b"echo ") {
        send_output(text);
        send_output(b"\n");
    } else if let Some(name) = line.strip_prefix(b"run ") {
        run_image(name);
    } else if let Some(name) = line.strip_prefix(b"exec ") {
        if name.is_empty() || name.len() > 16 {
            send_output(BAD_NAME);
        } else if rt::exec(name).is_err() {
            send_output(EXEC_FAILED);
        }
    } else if line == b"exit" {
        send_output(b"funos-shell: bye\n");
        rt::exit(42);
    } else {
        send_output(UNKNOWN);
    }
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    send_output(b"funos-shell: ready\n");
    let mut line = [0u8; 63];
    let mut length = 0usize;
    let mut swallow_lf = false;
    loop {
        send_output(b"funos> ");
        loop {
            let byte = read_byte();
            if swallow_lf {
                swallow_lf = false;
                if byte == b'\n' {
                    continue;
                }
            }
            match byte {
                b'\r' | b'\n' => {
                    swallow_lf = byte == b'\r';
                    send_output(b"\n");
                    execute(&line[..length]);
                    length = 0;
                    break;
                }
                b'\x08' | b'\x7f' => {
                    if length > 0 {
                        length -= 1;
                        send_output(b"\x08 \x08");
                    }
                }
                0x20..=0x7e => {
                    if length < line.len() {
                        line[length] = byte;
                        length += 1;
                        send_output(&[byte]);
                    }
                }
                _ => {}
            }
        }
    }
}
