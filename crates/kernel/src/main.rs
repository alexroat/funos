//! capax microkernel entry and M1 boot summary.
//!
//! M1 only establishes boot, early serial output, a normalized boot summary,
//! and a panic path. Scheduler, isolation, capabilities, and services begin in
//! M2/M3 and are intentionally absent here.

#![no_std]
#![no_main]
#![deny(unsafe_op_in_unsafe_fn)]
// The scheduler bring-up image shares the GDT/IDT/user support module while
// the user process itself is not run there. Keep normal builds strict.
#![cfg_attr(
    all(
        feature = "sched-smoke",
        any(
            target_arch = "x86",
            target_arch = "x86_64",
            target_arch = "arm",
            target_arch = "aarch64"
        )
    ),
    allow(dead_code)
)]

mod arch;
mod boot;
mod console;
#[cfg(all(
    feature = "task-smoke",
    any(target_arch = "aarch64", target_arch = "x86_64")
))]
mod device_irq;
#[cfg(feature = "task-smoke")]
mod initrd;
mod memory;
mod percpu;
mod platform;
#[cfg(feature = "task-smoke")]
mod process;
#[cfg(all(
    feature = "sched-smoke",
    any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "arm",
        target_arch = "aarch64"
    )
))]
mod sched;
#[cfg(feature = "task-smoke")]
mod sleep;
#[cfg(feature = "sched-smoke")]
mod smp;
mod sync;
#[cfg(feature = "task-smoke")]
mod syscall;
#[cfg(feature = "sched-smoke")]
mod tlb;
#[cfg(feature = "task-tlb-smoke")]
mod tlb_test;
#[cfg(feature = "task-smoke")]
mod upcall;

use capax_abi::{BootInfo, BootModule, DeviceKind};

#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    use core::fmt::Write;

    // The panic handler must not itself panic. Writes to the UART are polled
    // and infallible from the kernel's point of view.
    let _ = console::Writer.write_fmt(format_args!("\ncapax: PANIC: {}\ncapax: HALT\n", info));
    arch::halt_forever()
}

fn kernel_main(info: BootInfo) -> ! {
    // The serial UART is initialized by the arch entry before any parser runs,
    // so this banner is reachable even when boot information is malformed.
    console::print(format_args!("\ncapax: booting\n"));
    console::print(format_args!(
        "capax: arch={} protocol={}\n",
        info.arch.as_str(),
        info.protocol.as_str()
    ));
    console::print(format_args!(
        "capax: memory_regions={} usable_bytes={} modules={}\n",
        info.memory_map_len,
        info.usable_memory_bytes(),
        info.modules_len
    ));
    console::print(format_args!(
        "capax: cpus={} start={}\n",
        info.cpus().len(),
        info.cpu_start.as_str()
    ));
    for (index, cpu) in info.cpus().iter().enumerate() {
        console::print(format_args!(
            "capax: cpu[{}] id={:#x}\n",
            index, cpu.hardware_id
        ));
    }

    for (index, region) in info.memory().iter().enumerate() {
        console::print(format_args!(
            "capax: mem[{}] base={:#x} len={:#x} kind={}\n",
            index,
            region.base,
            region.len,
            region.kind.as_str()
        ));
    }

    for (index, module) in info.modules().iter().enumerate() {
        print_boot_module(index, module);
    }

    match info.dtb {
        Some(dtb) => console::print(format_args!(
            "capax: dtb address={:#x} len={:#x}\n",
            dtb.address, dtb.len
        )),
        None => console::print(format_args!("capax: dtb=none\n")),
    }

    match info.framebuffer {
        Some(fb) => console::print(format_args!(
            "capax: framebuffer address={:#x} width={} height={} pitch={} bpp={} kind={:?}\n",
            fb.address, fb.width, fb.height, fb.pitch, fb.bpp, fb.kind
        )),
        None => console::print(format_args!("capax: framebuffer=none\n")),
    }

    if info.command_line.is_empty() {
        console::print(format_args!("capax: cmdline=\"\"\n"));
    } else {
        console::print(format_args!(
            "capax: cmdline=\"{}\"\n",
            info.command_line.as_str()
        ));
    }

    let mut virtio_mmio = 0usize;
    for device in info.devices() {
        if device.kind == DeviceKind::VirtioMmio {
            virtio_mmio += 1;
        }
    }
    console::print(format_args!(
        "capax: devices={} virtio_mmio={}\n",
        info.devices().len(),
        virtio_mmio
    ));
    if let Some(device) = info.devices().first() {
        console::print(format_args!(
            "capax: device[0] kind={} base={:#x} len={:#x} irq={}\n",
            device.kind.as_str(),
            device.mmio_base,
            device.mmio_len,
            device.irq
        ));
    }

    if info.truncated() {
        console::print(format_args!(
            "capax: boot-info truncated memory_map={} modules={} devices={} cpus={}\n",
            info.memory_map_truncated,
            info.modules_truncated,
            info.devices_truncated,
            info.cpus_truncated
        ));
        panic!("capax: boot information was truncated");
    }

    memory::init(&info);

    #[cfg(any(
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "arm",
        target_arch = "aarch64"
    ))]
    arch::protect_kernel_memory(&info);
    percpu::init(&info);

    console::print(format_args!("capax: boot OK\n"));
    arch::start_secondary_cpus(&info);
    console::print(format_args!(
        "capax: smp online={} boot={}\n",
        percpu::online_count(),
        percpu::boot_index()
    ));
    console::print(format_args!(
        "capax: smp ap_timers={}\n",
        percpu::timer_ok_count()
    ));

    #[cfg(feature = "task-smoke")]
    {
        crate::process::init(&info);
        crate::syscall::self_test();
        if !crate::arch::vm_teardown_self_test() {
            panic!("capax: VM teardown self-test failed");
        }
        console::print(format_args!("capax: vm self-test ok\n"));
    }

    #[cfg(all(
        feature = "init-smoke",
        not(feature = "panic-smoke"),
        target_arch = "aarch64"
    ))]
    {
        match info.modules().first() {
            Some(module) => {
                if !crate::initrd::init(module.start, module.len) {
                    panic!("init-smoke: invalid initrd archive");
                }
                crate::arch::run_init_smoke()
            }
            None => {
                console::print(format_args!("capax: initrd module missing\n"));
                panic!("init-smoke requires an initrd boot module");
            }
        }
    }

    #[cfg(all(
        feature = "init-smoke",
        not(feature = "panic-smoke"),
        target_arch = "x86_64"
    ))]
    {
        match info.modules().first() {
            Some(module) => {
                if !crate::initrd::init(module.start, module.len) {
                    panic!("init-smoke: invalid initrd archive");
                }
                crate::arch::run_init_smoke()
            }
            None => {
                console::print(format_args!("capax: initrd module missing\n"));
                panic!("init-smoke requires an initrd boot module");
            }
        }
    }

    #[cfg(all(
        feature = "init-smoke",
        not(feature = "panic-smoke"),
        not(any(target_arch = "aarch64", target_arch = "x86_64"))
    ))]
    {
        console::print(format_args!("capax: init-smoke is arm64/x86_64-only\n"));
        arch::halt_forever()
    }

    #[cfg(all(
        feature = "smp-exec-smoke",
        not(feature = "panic-smoke"),
        not(feature = "init-smoke"),
        target_arch = "aarch64"
    ))]
    {
        match info.modules().first() {
            Some(module) => {
                if !crate::initrd::init(module.start, module.len) {
                    panic!("smp-exec-smoke: invalid initrd archive");
                }
                crate::arch::run_smp_exec_smoke()
            }
            None => {
                console::print(format_args!("capax: initrd module missing\n"));
                panic!("smp-exec-smoke requires an initrd boot module");
            }
        }
    }

    #[cfg(all(
        feature = "smp-exec-smoke",
        not(feature = "panic-smoke"),
        not(feature = "init-smoke"),
        not(target_arch = "aarch64")
    ))]
    {
        console::print(format_args!("capax: smp-exec-smoke is arm64-only\n"));
        arch::halt_forever()
    }

    #[cfg(feature = "panic-smoke")]
    {
        console::print(format_args!("capax: panic smoke requested\n"));
        panic!("capax panic-smoke test");
    }

    #[cfg(all(
        not(feature = "panic-smoke"),
        not(feature = "init-smoke"),
        not(feature = "smp-exec-smoke")
    ))]
    {
        #[cfg(all(
            feature = "task-stress-smoke",
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_task_stress_smoke();

        #[cfg(all(
            feature = "task-tlb-smoke",
            not(feature = "task-stress-smoke"),
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_task_tlb_smoke();

        #[cfg(all(
            feature = "task-timer-smoke",
            not(feature = "task-tlb-smoke"),
            not(feature = "task-stress-smoke"),
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_task_timer_smoke();

        #[cfg(all(
            feature = "task-multi-smoke",
            not(feature = "task-timer-smoke"),
            not(feature = "task-tlb-smoke"),
            not(feature = "task-stress-smoke"),
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_task_multi_smoke();

        #[cfg(all(
            feature = "smp-ipc-smoke",
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_smp_ipc_smoke();

        #[cfg(all(
            feature = "smp-user-smoke",
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_smp_user_smoke();

        #[cfg(all(
            feature = "task-smoke",
            not(feature = "task-multi-smoke"),
            not(feature = "task-timer-smoke"),
            not(feature = "task-tlb-smoke"),
            not(feature = "smp-ipc-smoke"),
            not(feature = "smp-user-smoke"),
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_task_smoke();

        #[cfg(all(
            feature = "smp-irq-tlb-smoke",
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_smp_irq_tlb_smoke();

        #[cfg(all(
            feature = "smp-tlb-multi-smoke",
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_smp_tlb_multi_smoke();

        #[cfg(all(
            feature = "smp-sched-smoke",
            not(feature = "smp-irq-tlb-smoke"),
            not(feature = "smp-tlb-multi-smoke"),
            any(
                target_arch = "aarch64",
                target_arch = "x86_64",
                target_arch = "x86",
                target_arch = "arm"
            )
        ))]
        arch::run_smp_sched_smoke();

        #[cfg(all(
            feature = "sched-smoke",
            not(feature = "smp-sched-smoke"),
            not(feature = "task-smoke"),
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_sched_smoke();

        #[cfg(all(
            feature = "user-smoke",
            not(feature = "sched-smoke"),
            any(
                target_arch = "x86",
                target_arch = "x86_64",
                target_arch = "arm",
                target_arch = "aarch64"
            )
        ))]
        arch::run_user_smoke();

        arch::halt_forever()
    }
}

fn print_boot_module(index: usize, module: &BootModule) {
    console::print(format_args!(
        "capax: module[{}] start={:#x} len={:#x}\n",
        index, module.start, module.len
    ));
}
