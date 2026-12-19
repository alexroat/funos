//! M4a init supervisor.
//!
//! It verifies spawn/wait, delegates DeviceDirectory ownership and exclusive
//! device claims to a separate device-manager service, probes/maps the
//! transferred Device capabilities, hands the GPU Device capability to the
//! display service, and starts the console/shell services with endpoint
//! capabilities.

#![no_std]
#![no_main]

use capax_runtime as rt;

static HELLO: &[u8] = b"capax-init: hello\n";
static CHILD_NAME: &[u8] = b"child";
static CONSOLE_NAME: &[u8] = b"console";
static SHELL_NAME: &[u8] = b"shell";
static SPAWNED_CHILD: &[u8] = b"capax-init: spawned child\n";
static CHILD_EXIT: &[u8] = b"capax-init: child exit=7\n";
static SPAWN_FAILED: &[u8] = b"capax-init: spawn failed\n";
static UNEXPECTED: &[u8] = b"capax-init: unexpected status\n";
static SERVICES: &[u8] = b"capax-init: services started\n";
static SHELL_EXIT: &[u8] = b"capax-init: shell exit=";
static SHARED_NAME: &[u8] = b"shared";
static SHARED_OK: &[u8] = b"capax-init: shared memory ok\n";
static SHARED_FAILED: &[u8] = b"capax-init: shared memory failed\n";
static NOTIFIER_NAME: &[u8] = b"notifier";
static NOTIFICATION_OK: &[u8] = b"capax-init: notification wait ok\n";
static CAP_TRANSFER_OK: &[u8] = b"capax-init: capability transfer ok\n";
static NOTIFICATION_FAILED: &[u8] = b"capax-init: notification wait failed\n";
static DEVICE_GPU_FOUND: &[u8] = b"capax-init: gpu device found\n";
static DEVICE_INPUT_FOUND: &[u8] = b"capax-init: input device found\n";
static DEVICE_INPUT2_FOUND: &[u8] = b"capax-init: second input device found\n";
static DEVICE_BLOCK_FOUND: &[u8] = b"capax-init: block device found\n";
static DEVICE_NET_FOUND: &[u8] = b"capax-init: net device found\n";
static DEVICE_AUDIO_FOUND: &[u8] = b"capax-init: audio device found\n";
static DEVICE_PROBE_DONE: &[u8] = b"capax-init: device probe done\n";
static DEVICE_PROBE_FAILED: &[u8] = b"capax-init: device probe failed\n";
static DMA_BUFFER_OK: &[u8] = b"capax-init: dma buffer mapping ok\n";
static SURFACE_OK: &[u8] = b"capax-init: surface mapping ok\n";
static BUFFER_FAILED: &[u8] = b"capax-init: dma/surface mapping failed\n";
static DEVICE_IRQ_OK: &[u8] = b"capax-init: device irq path ok\n";
static DISPLAY_NAME: &[u8] = b"display";
static DISPLAY_STARTED: &[u8] = b"capax-init: display started\n";
static DEVICE_MANAGER_NAME: &[u8] = b"device-manager";
static DEVICE_MANAGER_STARTED: &[u8] = b"capax-init: device manager started\n";
static DEVICE_MANAGER_WAIT_FAILED: &[u8] = b"capax-init: device manager wait failed\n";
static DEVICE_MANAGER_SEND_FAILED: &[u8] = b"capax-init: device manager send failed\n";
static DEVICE_MANAGER_COUNT_FAILED: &[u8] = b"capax-init: device manager count failed\n";
static DEVICE_MANAGER_COUNT_TAG: &[u8] = b"capax-init: device manager count tag\n";
static DEVICE_MANAGER_CAP_FAILED: &[u8] = b"capax-init: device manager cap failed\n";
static DEVICE_MANAGER_EXIT: &[u8] = b"capax-init: device manager exit\n";
static BLOCK_NAME: &[u8] = b"block";
static BLOCK_STARTED: &[u8] = b"capax-init: block started\n";
static FS_NAME: &[u8] = b"fs";
static FS_STARTED: &[u8] = b"capax-init: filesystem started\n";
static NET_NAME: &[u8] = b"net";
static NET_STARTED: &[u8] = b"capax-init: net started\n";
static AUDIO_NAME: &[u8] = b"audio";
static AUDIO_STARTED: &[u8] = b"capax-init: audio started\n";
static INPUT_NAME: &[u8] = b"input";
static INPUT_STARTED: &[u8] = b"capax-init: input started\n";
static INPUT2_STARTED: &[u8] = b"capax-init: pointer input started\n";
#[cfg(not(feature = "desktop-ui"))]
static TERMINAL_NAME: &[u8] = b"terminal";
#[cfg(not(feature = "desktop-ui"))]
static TERMINAL_STARTED: &[u8] = b"capax-init: terminal started\n";
#[cfg(feature = "desktop-ui")]
static DESKTOP_NAME: &[u8] = b"desktop";
#[cfg(feature = "desktop-ui")]
static DESKTOP_STARTED: &[u8] = b"capax-init: desktop started\n";

fn send_output(handle: u32, mut bytes: &[u8]) {
    while !bytes.is_empty() {
        let length = if bytes.len() > 52 { 52 } else { bytes.len() };
        let message = match rt::output_message(&bytes[..length]) {
            Some(message) => message,
            None => return,
        };
        loop {
            match rt::endpoint_send_blocking(handle, &message) {
                Ok(()) => break,
                Err(rt::ERROR_WOULD_BLOCK) => continue,
                Err(_) => return,
            }
        }
        bytes = &bytes[length..];
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

fn send_decimal(handle: u32, value: u32) {
    let mut buffer = [0u8; 10];
    let mut index = buffer.len();
    let mut value = value;
    loop {
        index -= 1;
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    send_output(handle, &buffer[index..]);
}

fn wait_for_exit(handle: u32) -> Option<u32> {
    loop {
        match rt::wait_blocking(handle) {
            Ok(code) => return Some(code),
            Err(rt::ERROR_WOULD_BLOCK) => continue,
            Err(_) => return None,
        }
    }
}

struct Devices {
    gpu: u32,
    input: u32,
    input2: u32,
    block: u32,
    net: u32,
    audio: u32,
}

fn probe_devices() -> Option<Devices> {
    let manager_requests = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(DEVICE_PROBE_FAILED);
            return None;
        }
    };
    let manager_replies = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(DEVICE_PROBE_FAILED);
            return None;
        }
    };
    let manager = spawn_required(DEVICE_MANAGER_NAME, manager_requests, manager_replies);
    let _ = rt::write(DEVICE_MANAGER_STARTED);
    let directory_message = rt::Message::new(rt::MSG_DEVICE_MANAGER_DIRECTORY);
    if rt::endpoint_send_cap_blocking(manager_requests, &directory_message, rt::BOOTSTRAP_CAP0)
        .is_err()
    {
        let _ = rt::write(DEVICE_MANAGER_SEND_FAILED);
        return None;
    }
    let count_message = match rt::endpoint_recv_blocking(manager_replies) {
        Ok(message) => message,
        Err(_) => {
            let _ = rt::write(DEVICE_MANAGER_COUNT_FAILED);
            return None;
        }
    };
    if count_message.tag != rt::MSG_DEVICE_MANAGER_COUNT {
        let _ = rt::write(DEVICE_MANAGER_COUNT_TAG);
        return None;
    }
    let count = count_message.words[0];
    let probe_endpoint = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(DEVICE_PROBE_FAILED);
            return None;
        }
    };
    let mut gpu = 0u32;
    let mut input = 0u32;
    let mut input2 = 0u32;
    let mut block = 0u32;
    let mut net = 0u32;
    let mut audio = 0u32;
    let mut probed = false;
    let mut irq_tested = false;
    let mut index = 0u32;
    while index < count {
        let received = match rt::endpoint_recv_cap_blocking(manager_replies) {
            Ok(received) if received.message.tag == rt::MSG_DEVICE_MANAGER_DEVICE => received,
            _ => {
                let _ = rt::write(DEVICE_MANAGER_CAP_FAILED);
                return None;
            }
        };
        let handle = received.capability;
        if handle == 0 {
            let _ = rt::write(DEVICE_MANAGER_CAP_FAILED);
            return None;
        }
        let address = match rt::device_map(handle) {
            Ok(address) => address,
            Err(_) => {
                let _ = rt::cap_revoke(handle);
                let _ = rt::write(DEVICE_PROBE_FAILED);
                return None;
            }
        };
        let description = match rt::device_info(handle) {
            Ok(description) => description,
            Err(_) => {
                let _ = rt::cap_revoke(handle);
                let _ = rt::write(DEVICE_PROBE_FAILED);
                return None;
            }
        };
        if !probed {
            // A device MMIO page must not be accepted as an ordinary user
            // syscall buffer. The kernel's normal-memory page check must reject
            // address before any device register is read.
            if !matches!(
                rt::endpoint_send_at(probe_endpoint, address),
                Err(rt::ERROR_INVALID_ADDRESS)
            ) {
                let _ = rt::cap_revoke(handle);
                let _ = rt::write(DEVICE_PROBE_FAILED);
                return None;
            }
            probed = true;
        }
        if !irq_tested {
            // Exercise the user wait/ack path without arming a real interrupt:
            // no event is pending yet, so a non-blocking wait must return
            // WouldBlock, and ack must clear the still-disabled interrupt
            // state on both GIC and legacy-PIC targets.
            if !matches!(
                rt::device_irq_wait(handle, false),
                Err(rt::ERROR_WOULD_BLOCK)
            ) {
                let _ = rt::cap_revoke(handle);
                let _ = rt::write(DEVICE_PROBE_FAILED);
                return None;
            }
            if rt::device_irq_ack(handle).is_err() {
                let _ = rt::cap_revoke(handle);
                let _ = rt::write(DEVICE_PROBE_FAILED);
                return None;
            }
            irq_tested = true;
        }
        // VirtIO MMIO exposes DeviceID at register offset 8. A virtio-pci
        // device has no such register in its common configuration; the PCI
        // scan supplies the device id in the DeviceDescription.
        let id = if description.kind == rt::DEVICE_KIND_VIRTIO_PCI {
            description.device_id
        } else {
            // SAFETY: device_map mapped the device's MMIO page and returned
            // its base.
            unsafe { core::ptr::read_volatile((address + 8) as *const u32) }
        };
        if id == 16 {
            gpu = handle;
            let _ = rt::write(DEVICE_GPU_FOUND);
        } else if id == 18 {
            if input == 0 {
                input = handle;
                let _ = rt::write(DEVICE_INPUT_FOUND);
            } else if input2 == 0 {
                input2 = handle;
                let _ = rt::write(DEVICE_INPUT2_FOUND);
            } else {
                let _ = rt::cap_revoke(handle);
            }
        } else if id == 2 {
            block = handle;
            let _ = rt::write(DEVICE_BLOCK_FOUND);
        } else if id == 1 {
            net = handle;
            let _ = rt::write(DEVICE_NET_FOUND);
        } else if id == 25 {
            audio = handle;
            let _ = rt::write(DEVICE_AUDIO_FOUND);
        } else {
            let _ = rt::cap_revoke(handle);
        }
        index += 1;
    }
    // Keep the GPU and input Device capabilities; the caller hands the GPU to
    // the display service and retains the input capability for M4a.5.
    let _ = rt::cap_revoke(probe_endpoint);
    let _ = rt::cap_revoke(manager_requests);
    let _ = rt::cap_revoke(manager_replies);
    match rt::wait_blocking(manager) {
        Ok(0) => {}
        Ok(_) => {
            let _ = rt::write(DEVICE_MANAGER_EXIT);
            return None;
        }
        Err(_) => {
            let _ = rt::write(DEVICE_MANAGER_WAIT_FAILED);
            return None;
        }
    }
    let _ = rt::cap_revoke(manager);
    if irq_tested {
        let _ = rt::write(DEVICE_IRQ_OK);
    }
    let _ = rt::write(DEVICE_PROBE_DONE);
    Some(Devices {
        gpu,
        input,
        input2,
        block,
        net,
        audio,
    })
}

fn test_buffers() -> bool {
    let queue = match rt::dma_create(1, false) {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(BUFFER_FAILED);
            return false;
        }
    };
    let queue_va = match rt::dma_map(queue) {
        Ok(address) => address,
        Err(_) => {
            let _ = rt::write(BUFFER_FAILED);
            return false;
        }
    };
    let queue_phys = match rt::dma_phys(queue) {
        Ok(address) if address != 0 && address % 4096 == 0 => address,
        _ => {
            let _ = rt::write(BUFFER_FAILED);
            return false;
        }
    };
    // SAFETY: dma_map mapped the queue buffer as normal user memory.
    unsafe {
        core::ptr::write_volatile(queue_va as *mut u64, 0x5451_5545_5545_3031);
        if core::ptr::read_volatile(queue_va as *const u64) != 0x5451_5545_5545_3031 {
            let _ = rt::write(BUFFER_FAILED);
            return false;
        }
    }
    let _ = rt::write(DMA_BUFFER_OK);

    // A 640x480x4 scanout surface is 300 pages. Exercise the full surface
    // window capacity contract and a page at the end of the contiguous range.
    let surface = match rt::dma_create(300, true) {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(BUFFER_FAILED);
            return false;
        }
    };
    let surface_va = match rt::dma_map(surface) {
        Ok(address) => address,
        Err(_) => {
            let _ = rt::write(BUFFER_FAILED);
            return false;
        }
    };
    let surface_phys = match rt::dma_phys(surface) {
        Ok(address) if address != 0 && address % 4096 == 0 => address,
        _ => {
            let _ = rt::write(BUFFER_FAILED);
            return false;
        }
    };
    let last_page = surface_va + 299 * 4096;
    // SAFETY: dma_map mapped all 300 surface pages as normal user memory.
    unsafe {
        core::ptr::write_volatile(last_page as *mut u64, 0x5341_5246_4143_4531);
        if core::ptr::read_volatile(last_page as *const u64) != 0x5341_5246_4143_4531 {
            let _ = rt::write(BUFFER_FAILED);
            return false;
        }
    }
    // Keep these test buffers and their mappings alive until process
    // teardown; the display service creates its own queue and surface.
    let _ = (
        queue,
        queue_va,
        queue_phys,
        surface,
        surface_va,
        surface_phys,
    );
    let _ = rt::write(SURFACE_OK);
    true
}

fn spawn_required(name: &[u8], cap0: u32, cap1: u32) -> u32 {
    spawn_required4(name, cap0, cap1, 0, 0)
}

fn spawn_required3(name: &[u8], cap0: u32, cap1: u32, cap2: u32) -> u32 {
    spawn_required4(name, cap0, cap1, cap2, 0)
}

fn spawn_required4(name: &[u8], cap0: u32, cap1: u32, cap2: u32, cap3: u32) -> u32 {
    match rt::spawn(name, cap0, cap1, cap2, cap3) {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(SPAWN_FAILED);
            rt::exit(1);
        }
    }
}

fn spawn_required6(name: &[u8], caps: [u32; 6]) -> u32 {
    match rt::spawn_caps(name, &caps) {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(SPAWN_FAILED);
            rt::exit(1);
        }
    }
}

#[link_section = ".text._start"]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    let _ = rt::write(HELLO);
    let shared_handle = match rt::shared_create(1) {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(SHARED_FAILED);
            rt::exit(4);
        }
    };
    let shared_address = match rt::shared_map(shared_handle) {
        Ok(address) => address,
        Err(_) => {
            let _ = rt::write(SHARED_FAILED);
            rt::exit(4);
        }
    };
    let shared_child = spawn_required(SHARED_NAME, shared_handle, 0);
    match wait_for_exit(shared_child) {
        Some(7) => {}
        _ => {
            let _ = rt::write(UNEXPECTED);
            rt::exit(4);
        }
    }
    let _ = rt::cap_revoke(shared_child);
    // SAFETY: the shared page was mapped by this process and the child wrote
    // its magic before exiting.
    let magic = unsafe { core::ptr::read_volatile(shared_address as *const u64) };
    if magic != rt::SHARED_TEST_MAGIC {
        let _ = rt::write(SHARED_FAILED);
        rt::exit(4);
    }
    let _ = rt::write(SHARED_OK);

    let child = spawn_required(CHILD_NAME, 0, 0);
    let _ = rt::write(SPAWNED_CHILD);
    match wait_for_exit(child) {
        Some(7) => {
            let _ = rt::write(CHILD_EXIT);
        }
        _ => {
            let _ = rt::write(UNEXPECTED);
            rt::exit(1);
        }
    }
    let _ = rt::cap_revoke(child);

    let notification = match rt::notification_create() {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(NOTIFICATION_FAILED);
            rt::exit(5);
        }
    };
    let notifier = spawn_required(NOTIFIER_NAME, notification, 0);
    let bits = match rt::notification_wait(notification, 0b101, true) {
        Ok(bits) => bits,
        Err(_) => {
            let _ = rt::write(NOTIFICATION_FAILED);
            rt::exit(5);
        }
    };
    if bits != 0b101 {
        let _ = rt::write(NOTIFICATION_FAILED);
        rt::exit(5);
    }
    match wait_for_exit(notifier) {
        Some(7) => {}
        _ => {
            let _ = rt::write(UNEXPECTED);
            rt::exit(5);
        }
    }
    let _ = rt::cap_revoke(notifier);
    let _ = rt::cap_revoke(notification);
    let _ = rt::write(NOTIFICATION_OK);

    // M4a.2: move a notification capability through an endpoint, verify a
    // normal receive refuses the capability-bearing message, then use the
    // installed handle.
    let transfer_endpoint = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(NOTIFICATION_FAILED);
            rt::exit(6);
        }
    };
    let transfer_note = match rt::notification_create() {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(NOTIFICATION_FAILED);
            rt::exit(6);
        }
    };
    let moved_note = match rt::cap_dup(
        transfer_note,
        rt::RIGHTS_WAIT | rt::RIGHTS_SIGNAL | rt::RIGHTS_TRANSFER,
    ) {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(NOTIFICATION_FAILED);
            rt::exit(6);
        }
    };
    let transfer_message = rt::Message::new(0x4341_5000);
    if rt::endpoint_send_cap(transfer_endpoint, &transfer_message, moved_note).is_err() {
        let _ = rt::write(NOTIFICATION_FAILED);
        rt::exit(6);
    }
    if !matches!(
        rt::endpoint_recv(transfer_endpoint),
        Err(rt::ERROR_NOT_SUPPORTED)
    ) {
        let _ = rt::write(NOTIFICATION_FAILED);
        rt::exit(6);
    }
    let received = match rt::endpoint_recv_cap(transfer_endpoint) {
        Ok(received) => received,
        Err(_) => {
            let _ = rt::write(NOTIFICATION_FAILED);
            rt::exit(6);
        }
    };
    if received.message.tag != 0x4341_5000 || received.sender_badge != 0 || received.capability == 0
    {
        let _ = rt::write(NOTIFICATION_FAILED);
        rt::exit(6);
    }
    if rt::notification_signal(received.capability, 0b101).is_err() {
        let _ = rt::write(NOTIFICATION_FAILED);
        rt::exit(6);
    }
    if !matches!(
        rt::notification_wait(received.capability, 0b101, true),
        Ok(0b101)
    ) {
        let _ = rt::write(NOTIFICATION_FAILED);
        rt::exit(6);
    }
    let _ = rt::cap_revoke(received.capability);
    let _ = rt::cap_revoke(transfer_note);
    let _ = rt::cap_revoke(transfer_endpoint);
    let _ = rt::write(CAP_TRANSFER_OK);

    let devices = match probe_devices() {
        Some(devices) => devices,
        None => rt::exit(7),
    };
    if !test_buffers() {
        rt::exit(8);
    }
    let mut block_request = 0u32;
    let mut block_reply = 0u32;
    let _block_service = if devices.block != 0 {
        block_request = match rt::endpoint_create() {
            Ok(handle) => handle,
            Err(_) => {
                let _ = rt::write(SPAWN_FAILED);
                rt::exit(2);
            }
        };
        block_reply = match rt::endpoint_create() {
            Ok(handle) => handle,
            Err(_) => {
                let _ = rt::write(SPAWN_FAILED);
                rt::exit(2);
            }
        };
        let handle = spawn_required3(BLOCK_NAME, devices.block, block_request, block_reply);
        let _ = rt::write(BLOCK_STARTED);
        let _ = rt::cap_revoke(devices.block);
        handle
    } else {
        0
    };
    let mut fs_request = 0u32;
    let mut fs_reply = 0u32;
    let _filesystem_service = if devices.block != 0 {
        fs_request = match rt::endpoint_create() {
            Ok(handle) => handle,
            Err(_) => {
                let _ = rt::write(SPAWN_FAILED);
                rt::exit(2);
            }
        };
        fs_reply = match rt::endpoint_create() {
            Ok(handle) => handle,
            Err(_) => {
                let _ = rt::write(SPAWN_FAILED);
                rt::exit(2);
            }
        };
        let handle = spawn_required4(FS_NAME, block_request, block_reply, fs_request, fs_reply);
        let _ = rt::write(FS_STARTED);
        handle
    } else {
        0
    };
    let mut net_request = 0u32;
    let mut net_reply = 0u32;
    let _net_service = if devices.net != 0 {
        net_request = match rt::endpoint_create() {
            Ok(handle) => handle,
            Err(_) => {
                let _ = rt::write(SPAWN_FAILED);
                rt::exit(2);
            }
        };
        net_reply = match rt::endpoint_create() {
            Ok(handle) => handle,
            Err(_) => {
                let _ = rt::write(SPAWN_FAILED);
                rt::exit(2);
            }
        };
        let handle = spawn_required3(NET_NAME, devices.net, net_request, net_reply);
        let _ = rt::write(NET_STARTED);
        let _ = rt::cap_revoke(devices.net);
        handle
    } else {
        0
    };
    let mut audio_control = 0u32;
    let _audio_service = if devices.audio != 0 {
        audio_control = match rt::endpoint_create() {
            Ok(handle) => handle,
            Err(_) => {
                let _ = rt::write(SPAWN_FAILED);
                rt::exit(2);
            }
        };
        let handle = spawn_required(AUDIO_NAME, devices.audio, audio_control);
        let _ = rt::write(AUDIO_STARTED);
        let _ = rt::cap_revoke(devices.audio);
        handle
    } else {
        0
    };
    let mut display_control = 0u32;
    let _display = if devices.gpu != 0 {
        display_control = match rt::endpoint_create() {
            Ok(handle) => handle,
            Err(_) => {
                let _ = rt::write(SPAWN_FAILED);
                rt::exit(2);
            }
        };
        let handle = spawn_required(DISPLAY_NAME, devices.gpu, display_control);
        let _ = rt::write(DISPLAY_STARTED);
        let _ = rt::cap_revoke(devices.gpu);
        handle
    } else {
        0
    };
    let mut input_events = 0u32;
    let _input_service = if devices.input != 0 {
        input_events = match rt::endpoint_create() {
            Ok(handle) => handle,
            Err(_) => {
                let _ = rt::write(SPAWN_FAILED);
                rt::exit(2);
            }
        };
        let handle = spawn_required(INPUT_NAME, devices.input, input_events);
        let _ = rt::write(INPUT_STARTED);
        let _ = rt::cap_revoke(devices.input);
        handle
    } else {
        0
    };
    let _input_service2 = if devices.input2 != 0 {
        let handle = spawn_required(INPUT_NAME, devices.input2, input_events);
        let _ = rt::write(INPUT2_STARTED);
        let _ = rt::cap_revoke(devices.input2);
        handle
    } else {
        0
    };

    // A visual system has both a GPU and a keyboard. The terminal service owns
    // the terminal-to-shell endpoints, consumes the shared input/shell-output
    // endpoint, and receives the display surface/damage capabilities from the
    // display service. Without both devices, keep the M3 serial console/shell.
    if devices.gpu != 0 && devices.input != 0 {
        #[cfg(feature = "desktop-ui")]
        let ui_name = DESKTOP_NAME;
        #[cfg(not(feature = "desktop-ui"))]
        let ui_name = TERMINAL_NAME;
        let terminal = spawn_required6(
            ui_name,
            [
                input_events,
                display_control,
                fs_request,
                fs_reply,
                net_request,
                net_reply,
            ],
        );
        #[cfg(feature = "desktop-ui")]
        let _ = rt::write(DESKTOP_STARTED);
        #[cfg(not(feature = "desktop-ui"))]
        let _ = rt::write(TERMINAL_STARTED);
        let _ = wait_for_exit(terminal);
        let _ = (
            _display,
            _input_service,
            _input_service2,
            _block_service,
            _filesystem_service,
            _net_service,
            net_request,
            net_reply,
            _audio_service,
            audio_control,
            block_request,
            block_reply,
            fs_request,
            fs_reply,
            display_control,
            input_events,
            terminal,
        );
        rt::exit(0);
    }

    let output_endpoint = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(SPAWN_FAILED);
            rt::exit(2);
        }
    };
    let input_endpoint = match rt::endpoint_create() {
        Ok(handle) => handle,
        Err(_) => {
            let _ = rt::write(SPAWN_FAILED);
            rt::exit(2);
        }
    };
    let _console = spawn_required(CONSOLE_NAME, output_endpoint, input_endpoint);
    let shell = spawn_required6(
        SHELL_NAME,
        [
            output_endpoint,
            input_endpoint,
            fs_request,
            fs_reply,
            net_request,
            net_reply,
        ],
    );
    let _ = rt::cap_revoke(input_endpoint);
    let _ = rt::write(SERVICES);

    let status = match wait_for_exit(shell) {
        Some(status) => status,
        None => {
            let _ = rt::write(UNEXPECTED);
            rt::exit(3);
        }
    };
    // Send through the console service so this status is serialized after the
    // shell's final output messages in the shared endpoint queue.
    send_output(output_endpoint, SHELL_EXIT);
    send_decimal(output_endpoint, status);
    send_output(output_endpoint, b"\n");
    let _ = rt::cap_revoke(shell);
    let _ = rt::cap_revoke(output_endpoint);
    let _ = (_display, _input_service, display_control, input_events);
    rt::exit(0);
}
