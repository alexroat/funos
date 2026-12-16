//! Platform-specific boot constants.
//!
//! M1 supports the QEMU `virt` platform only, so this is deliberately a small
//! compile-time seam rather than a trait hierarchy. Board support (i.MX6,
//! Orange Pi, ...) replaces these constants with device-tree or ACPI driven
//! discovery without changing the arch or kernel-core modules.

#[cfg(any(target_arch = "arm", target_arch = "aarch64"))]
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
