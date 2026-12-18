//! Platform-specific boot constants.
//!
//! The platform is selected at compile time per board target. The `qemu_virt`
//! module remains the reference target; `allwinner_h3` is the first board-like
//! target (QEMU `orangepi-pc`, later the physical Orange Pi PC). This is a
//! compile-time seam, not a trait hierarchy.

#[cfg(all(
    any(target_arch = "arm", target_arch = "aarch64"),
    not(all(target_arch = "arm", feature = "board-h3"))
))]
pub mod qemu_virt {
    /// Base of DRAM on the QEMU `virt` machine.
    pub const RAM_BASE: usize = 0x4000_0000;
    /// PL011 UART0 on the QEMU `virt` machine.
    pub const UART0_BASE: usize = 0x0900_0000;
    /// GICv2 distributor on the QEMU `virt` machine.
    pub const GICD_BASE: usize = 0x0800_0000;
    /// GICv2 CPU interface on the QEMU `virt` machine.
    pub const GICC_BASE: usize = 0x0801_0000;
    /// QEMU places an automatically loaded DTB at the RAM base for ELF images
    /// linked above it, but does not pass the pointer in the boot registers.
    pub const DTB_FALLBACK: u64 = RAM_BASE as u64;
}

/// Allwinner H3 / Orange Pi PC constants (arm32).
///
/// QEMU's `orangepi-pc` machine models the H3 UART0, GIC-400, SD host, EMAC,
/// USB host and display/audio blocks. The physical Orange Pi PC has 1 GiB of
/// DRAM at 0x4000_0000. The first 2 MiB of DRAM is reserved here for the
/// bootloader/DTB area, matching the current kernel link address at
/// 0x4020_0000.
#[cfg(all(target_arch = "arm", feature = "board-h3"))]
pub mod allwinner_h3 {
    use funos_abi::{Arch, BootInfo, BootProtocol, CpuStartMethod, MemoryKind, MemoryRegion};

    pub const RAM_BASE: usize = 0x4000_0000;
    pub const RAM_SIZE: u64 = 0x4000_0000;
    pub const BOOT_AREA_SIZE: u64 = 0x0020_0000;
    pub const UART0_BASE: usize = 0x01c2_8000;
    pub const GICD_BASE: usize = 0x01c8_1000;
    pub const GICC_BASE: usize = 0x01c8_2000;

    /// Synthetic BootInfo for the first QEMU H3 boot milestone.
    ///
    /// The ARM32 H3 QEMU boot path does not yet parse the H3 device tree for
    /// memory/cpu resources. It reserves the first 2 MiB for the boot area and
    /// exposes the remainder as usable RAM, with only CPU0 online until the H3
    /// CPUCFG/PSCI SMP path is implemented. Later H3 increments replace this
    /// with device-tree/ACPI-driven resources and add initrd/SD modules.
    pub fn boot_info() -> BootInfo {
        let mut info = BootInfo::new(Arch::Arm32, BootProtocol::Unknown);
        let _ = info.push_memory(MemoryRegion::new(
            RAM_BASE as u64,
            BOOT_AREA_SIZE,
            MemoryKind::Reserved,
        ));
        let _ = info.push_memory(MemoryRegion::new(
            (RAM_BASE as u64) + BOOT_AREA_SIZE,
            RAM_SIZE - BOOT_AREA_SIZE,
            MemoryKind::Usable,
        ));
        let _ = info.push_cpu(0);
        info.set_cpu_start(CpuStartMethod::Unknown);
        info
    }
}

/// Active board constants for the arm/arm64 code that still uses the narrow
/// compile-time platform seam.
#[cfg(all(target_arch = "arm", feature = "board-h3"))]
pub use allwinner_h3 as board;
#[cfg(all(
    any(target_arch = "arm", target_arch = "aarch64"),
    not(all(target_arch = "arm", feature = "board-h3"))
))]
pub use qemu_virt as board;
