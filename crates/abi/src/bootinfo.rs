//! Normalized boot information shared by all four architectures.
//!
//! The boot path is the only place that knows about firmware or bootloader
//! formats. Everything after it consumes `BootInfo` and is arch-independent.
//! All physical addresses are carried as `u64` so 32-bit targets do not truncate
//! a memory region supplied by firmware.

/// Maximum number of memory-map entries retained from the bootloader.
pub const MAX_MEMORY_REGIONS: usize = 64;
/// Maximum number of boot modules retained (initrd and future boot modules).
pub const MAX_BOOT_MODULES: usize = 8;
/// Maximum number of platform devices retained from boot discovery.
pub const MAX_DEVICES: usize = 32;
/// Maximum command-line length retained from the bootloader.
pub const MAX_CMDLINE: usize = 256;
/// Maximum number of CPUs retained from the boot topology.
pub const MAX_CPUS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    X86_32,
    X86_64,
    Arm32,
    Arm64,
}

impl Arch {
    pub const fn as_str(self) -> &'static str {
        match self {
            Arch::X86_32 => "x86_32",
            Arch::X86_64 => "x86_64",
            Arch::Arm32 => "arm32",
            Arch::Arm64 => "arm64",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootProtocol {
    Multiboot2,
    Multiboot1,
    Pvh,
    DeviceTree,
    Unknown,
}

impl BootProtocol {
    pub const fn as_str(self) -> &'static str {
        match self {
            BootProtocol::Multiboot2 => "multiboot2",
            BootProtocol::Multiboot1 => "multiboot1",
            BootProtocol::Pvh => "pvh",
            BootProtocol::DeviceTree => "device-tree",
            BootProtocol::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CpuStartMethod {
    Unknown,
    Psci,
    Apic,
    SpinTable,
}

impl CpuStartMethod {
    pub const fn as_str(self) -> &'static str {
        match self {
            CpuStartMethod::Unknown => "unknown",
            CpuStartMethod::Psci => "psci",
            CpuStartMethod::Apic => "apic",
            CpuStartMethod::SpinTable => "spin-table",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuInfo {
    /// Hardware identity: MPIDR affinity on ARM, APIC/x2APIC id on x86.
    pub hardware_id: u64,
}

impl CpuInfo {
    pub const EMPTY: CpuInfo = CpuInfo { hardware_id: 0 };

    pub const fn new(hardware_id: u64) -> CpuInfo {
        CpuInfo { hardware_id }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryKind {
    Usable,
    Reserved,
    AcpiReclaimable,
    AcpiNvs,
    Bad,
    Bootloader,
    Kernel,
    Framebuffer,
    Unknown,
}

impl MemoryKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            MemoryKind::Usable => "usable",
            MemoryKind::Reserved => "reserved",
            MemoryKind::AcpiReclaimable => "acpi-reclaimable",
            MemoryKind::AcpiNvs => "acpi-nvs",
            MemoryKind::Bad => "bad",
            MemoryKind::Bootloader => "bootloader",
            MemoryKind::Kernel => "kernel",
            MemoryKind::Framebuffer => "framebuffer",
            MemoryKind::Unknown => "unknown",
        }
    }

    /// Translate a standard E820 / Multiboot memory-map type value.
    pub const fn from_standard_type(value: u32) -> MemoryKind {
        match value {
            1 => MemoryKind::Usable,
            2 => MemoryKind::Reserved,
            3 => MemoryKind::AcpiReclaimable,
            4 => MemoryKind::AcpiNvs,
            5 => MemoryKind::Bad,
            _ => MemoryKind::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryRegion {
    pub base: u64,
    pub len: u64,
    pub kind: MemoryKind,
}

impl MemoryRegion {
    pub const EMPTY: MemoryRegion = MemoryRegion {
        base: 0,
        len: 0,
        kind: MemoryKind::Unknown,
    };

    pub const fn new(base: u64, len: u64, kind: MemoryKind) -> MemoryRegion {
        MemoryRegion { base, len, kind }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootModule {
    pub start: u64,
    pub len: u64,
}

impl BootModule {
    pub const EMPTY: BootModule = BootModule { start: 0, len: 0 };

    pub const fn new(start: u64, len: u64) -> BootModule {
        BootModule { start, len }
    }
}

/// Platform-device classes recognized by the boot discovery parser.
///
/// The value is the typed form of a device-tree `compatible` string. It is not
/// a driver binding: the user-space device manager owns matching and probing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    VirtioMmio,
    VirtioPci,
    Unknown,
}

impl DeviceKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            DeviceKind::VirtioMmio => "virtio_mmio",
            DeviceKind::VirtioPci => "virtio_pci",
            DeviceKind::Unknown => "unknown",
        }
    }

    pub const fn as_u32(self) -> u32 {
        match self {
            DeviceKind::VirtioMmio => 1,
            DeviceKind::VirtioPci => 2,
            DeviceKind::Unknown => 0,
        }
    }
}

/// One discovered platform device. For arm QEMU virt `irq` is the resolved
/// GIC INTID (an SPI number from the device tree plus 32).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub kind: DeviceKind,
    /// For virtio-pci this is the allocated modern BAR base; user space maps
    /// `mmio_len` bytes at the per-device window slot.
    pub mmio_base: u64,
    pub mmio_len: u64,
    pub irq: u32,
    /// VirtIO device id (16 GPU, 18 input). Arm virtio-mmio discovery leaves
    /// this zero because the user device manager reads the MMIO register; the
    /// x86_64 PCI scan fills it from the PCI device id.
    pub device_id: u32,
    pub pci_bus: u8,
    pub pci_device: u8,
    pub pci_function: u8,
    pub pci_bar: u8,
    /// Modern virtio-pci capability offsets within the mapped BAR and the
    /// notify multiplier from the notify capability.
    pub common_offset: u32,
    pub isr_offset: u32,
    pub device_offset: u32,
    pub notify_offset: u32,
    pub notify_multiplier: u32,
}

impl DeviceInfo {
    pub const EMPTY: DeviceInfo = DeviceInfo {
        kind: DeviceKind::Unknown,
        mmio_base: 0,
        mmio_len: 0,
        irq: 0,
        device_id: 0,
        pci_bus: 0,
        pci_device: 0,
        pci_function: 0,
        pci_bar: 0,
        common_offset: 0,
        isr_offset: 0,
        device_offset: 0,
        notify_offset: 0,
        notify_multiplier: 0,
    };

    pub const fn new(kind: DeviceKind, mmio_base: u64, mmio_len: u64, irq: u32) -> DeviceInfo {
        DeviceInfo {
            kind,
            mmio_base,
            mmio_len,
            irq,
            device_id: 0,
            pci_bus: 0,
            pci_device: 0,
            pci_function: 0,
            pci_bar: 0,
            common_offset: 0,
            isr_offset: 0,
            device_offset: 0,
            notify_offset: 0,
            notify_multiplier: 0,
        }
    }

    pub fn description(&self) -> DeviceDescription {
        DeviceDescription {
            kind: self.kind.as_u32(),
            device_id: self.device_id,
            mmio_base: self.mmio_base,
            mmio_len: self.mmio_len,
            irq: self.irq,
            pci_bus: self.pci_bus,
            pci_device: self.pci_device,
            pci_function: self.pci_function,
            pci_bar: self.pci_bar,
            common_offset: self.common_offset,
            isr_offset: self.isr_offset,
            device_offset: self.device_offset,
            notify_offset: self.notify_offset,
            notify_multiplier: self.notify_multiplier,
            reserved: 0,
        }
    }
}

/// Stable C-layout description returned to a user-space device owner through
/// the DeviceInfo syscall. Kernel-internal DeviceInfo uses a Rust enum and is
/// not directly copied across the ABI.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceDescription {
    pub kind: u32,
    pub device_id: u32,
    pub mmio_base: u64,
    pub mmio_len: u64,
    pub irq: u32,
    pub pci_bus: u8,
    pub pci_device: u8,
    pub pci_function: u8,
    pub pci_bar: u8,
    pub common_offset: u32,
    pub isr_offset: u32,
    pub device_offset: u32,
    pub notify_offset: u32,
    pub notify_multiplier: u32,
    pub reserved: u32,
}

pub const DEVICE_KIND_UNKNOWN: u32 = 0;
pub const DEVICE_KIND_VIRTIO_MMIO: u32 = 1;
pub const DEVICE_KIND_VIRTIO_PCI: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DtbInfo {
    pub address: u64,
    pub len: u64,
}

impl DtbInfo {
    pub const fn new(address: u64, len: u64) -> DtbInfo {
        DtbInfo { address, len }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramebufferKind {
    Rgb,
    Bgr,
    Text,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramebufferInfo {
    pub address: u64,
    pub width: u32,
    pub height: u32,
    pub pitch: u32,
    pub bpp: u8,
    pub kind: FramebufferKind,
}

impl FramebufferInfo {
    pub const fn new(
        address: u64,
        width: u32,
        height: u32,
        pitch: u32,
        bpp: u8,
        kind: FramebufferKind,
    ) -> FramebufferInfo {
        FramebufferInfo {
            address,
            width,
            height,
            pitch,
            bpp,
            kind,
        }
    }
}

/// Fixed-capacity copy of the boot command line. Bytes are copied as-is; the
/// command line is not required to be valid UTF-8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandLine {
    bytes: [u8; MAX_CMDLINE],
    len: usize,
}

impl CommandLine {
    pub const fn empty() -> CommandLine {
        CommandLine {
            bytes: [0; MAX_CMDLINE],
            len: 0,
        }
    }

    /// Copy up to `MAX_CMDLINE` bytes. A trailing NUL, if present, is not
    /// stored. Returns true if the input was truncated.
    pub fn set(&mut self, input: &[u8]) -> bool {
        let mut end = input.len();
        while end > 0 && input[end - 1] == 0 {
            end -= 1;
        }
        let copy_len = if end > MAX_CMDLINE { MAX_CMDLINE } else { end };
        self.bytes[..copy_len].copy_from_slice(&input[..copy_len]);
        self.bytes[copy_len..].fill(0);
        self.len = copy_len;
        end > copy_len
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(self.as_bytes()).unwrap_or("<non-utf8>")
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// Architecture-independent boot result. Constructed once by the arch boot
/// module and then read-only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BootInfo {
    pub arch: Arch,
    pub protocol: BootProtocol,
    pub memory_map: [MemoryRegion; MAX_MEMORY_REGIONS],
    pub memory_map_len: usize,
    pub memory_map_truncated: bool,
    pub modules: [BootModule; MAX_BOOT_MODULES],
    pub modules_len: usize,
    pub modules_truncated: bool,
    pub devices: [DeviceInfo; MAX_DEVICES],
    pub devices_len: usize,
    pub devices_truncated: bool,
    pub dtb: Option<DtbInfo>,
    pub framebuffer: Option<FramebufferInfo>,
    pub command_line: CommandLine,
    pub cpus: [CpuInfo; MAX_CPUS],
    pub cpus_len: usize,
    pub cpus_truncated: bool,
    pub cpu_start: CpuStartMethod,
}

impl BootInfo {
    pub const fn new(arch: Arch, protocol: BootProtocol) -> BootInfo {
        BootInfo {
            arch,
            protocol,
            memory_map: [MemoryRegion::EMPTY; MAX_MEMORY_REGIONS],
            memory_map_len: 0,
            memory_map_truncated: false,
            modules: [BootModule::EMPTY; MAX_BOOT_MODULES],
            modules_len: 0,
            modules_truncated: false,
            devices: [DeviceInfo::EMPTY; MAX_DEVICES],
            devices_len: 0,
            devices_truncated: false,
            dtb: None,
            framebuffer: None,
            command_line: CommandLine::empty(),
            cpus: [CpuInfo::EMPTY; MAX_CPUS],
            cpus_len: 0,
            cpus_truncated: false,
            cpu_start: CpuStartMethod::Unknown,
        }
    }

    pub fn push_memory(&mut self, region: MemoryRegion) -> bool {
        if self.memory_map_len == MAX_MEMORY_REGIONS {
            self.memory_map_truncated = true;
            return false;
        }
        self.memory_map[self.memory_map_len] = region;
        self.memory_map_len += 1;
        true
    }

    pub fn push_module(&mut self, module: BootModule) -> bool {
        if self.modules_len == MAX_BOOT_MODULES {
            self.modules_truncated = true;
            return false;
        }
        self.modules[self.modules_len] = module;
        self.modules_len += 1;
        true
    }

    pub fn push_device(&mut self, device: DeviceInfo) -> bool {
        if self.devices_len == MAX_DEVICES {
            self.devices_truncated = true;
            return false;
        }
        self.devices[self.devices_len] = device;
        self.devices_len += 1;
        true
    }

    /// Mark memory-map truncation when a parser deliberately stops before
    /// BootInfo's fixed capacity (for example, an over-capacity PVH count).
    pub fn note_memory_truncation(&mut self) {
        self.memory_map_truncated = true;
    }

    /// Mark module truncation when a parser deliberately stops before the
    /// module table capacity.
    pub fn note_module_truncation(&mut self) {
        self.modules_truncated = true;
    }

    pub fn truncated(&self) -> bool {
        self.memory_map_truncated
            || self.modules_truncated
            || self.devices_truncated
            || self.cpus_truncated
    }

    pub fn memory(&self) -> &[MemoryRegion] {
        &self.memory_map[..self.memory_map_len]
    }

    pub fn modules(&self) -> &[BootModule] {
        &self.modules[..self.modules_len]
    }

    pub fn devices(&self) -> &[DeviceInfo] {
        &self.devices[..self.devices_len]
    }

    pub fn push_cpu(&mut self, hardware_id: u64) -> bool {
        if self.cpus_len == MAX_CPUS {
            self.cpus_truncated = true;
            return false;
        }
        self.cpus[self.cpus_len] = CpuInfo::new(hardware_id);
        self.cpus_len += 1;
        true
    }

    pub fn note_cpu_truncation(&mut self) {
        self.cpus_truncated = true;
    }

    pub fn cpus(&self) -> &[CpuInfo] {
        &self.cpus[..self.cpus_len]
    }

    pub fn set_cpu_start(&mut self, method: CpuStartMethod) {
        self.cpu_start = method;
    }

    pub fn set_command_line(&mut self, input: &[u8]) -> bool {
        self.command_line.set(input)
    }

    /// Total bytes in regions tagged `MemoryKind::Usable`.
    pub fn usable_memory_bytes(&self) -> u64 {
        let mut total = 0u64;
        let mut i = 0;
        while i < self.memory_map_len {
            if matches!(self.memory_map[i].kind, MemoryKind::Usable) {
                total = total.saturating_add(self.memory_map[i].len);
            }
            i += 1;
        }
        total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_boot_info_is_empty() {
        let info = BootInfo::new(Arch::X86_64, BootProtocol::Multiboot2);
        assert_eq!(info.memory().len(), 0);
        assert_eq!(info.modules().len(), 0);
        assert!(info.command_line.is_empty());
        assert_eq!(info.dtb, None);
        assert!(!info.memory_map_truncated);
        assert!(!info.modules_truncated);
        assert!(!info.devices_truncated);
        assert_eq!(info.devices().len(), 0);
        assert!(!info.cpus_truncated);
        assert_eq!(info.cpus().len(), 0);
        assert_eq!(info.cpu_start, CpuStartMethod::Unknown);
        assert!(!info.truncated());
    }

    #[test]
    fn cpu_topology_is_bounded_and_typed() {
        let mut info = BootInfo::new(Arch::Arm64, BootProtocol::DeviceTree);
        for index in 0..MAX_CPUS {
            assert!(info.push_cpu(0x8000_0000 + index as u64));
        }
        assert_eq!(info.cpus().len(), MAX_CPUS);
        assert_eq!(info.cpus()[1].hardware_id, 0x8000_0001);
        assert!(!info.push_cpu(0xdead));
        assert!(info.cpus_truncated);
        assert!(info.truncated());
        info.set_cpu_start(CpuStartMethod::Psci);
        assert_eq!(info.cpu_start.as_str(), "psci");
    }

    #[test]
    fn memory_map_pushes_until_capacity() {
        let mut info = BootInfo::new(Arch::Arm64, BootProtocol::DeviceTree);
        for i in 0..MAX_MEMORY_REGIONS {
            assert!(info.push_memory(MemoryRegion::new(
                (i as u64) << 32,
                0x1000,
                MemoryKind::Usable
            )));
        }
        assert!(!info.push_memory(MemoryRegion::new(0, 0x1000, MemoryKind::Usable)));
        assert_eq!(info.memory().len(), MAX_MEMORY_REGIONS);
        assert_eq!(info.memory()[0].base, 0);
        assert_eq!(
            info.memory()[MAX_MEMORY_REGIONS - 1].base,
            ((MAX_MEMORY_REGIONS - 1) as u64) << 32
        );
        assert!(info.memory_map_truncated);
        assert!(info.truncated());
    }

    #[test]
    fn module_table_truncation_is_signalled() {
        let mut info = BootInfo::new(Arch::X86_64, BootProtocol::Multiboot2);
        for index in 0..MAX_BOOT_MODULES {
            assert!(info.push_module(BootModule::new((index as u64) << 20, 0x1000)));
        }
        assert!(!info.modules_truncated);
        assert!(!info.push_module(BootModule::new(0xffff, 0x1000)));
        assert!(info.modules_truncated);
        assert!(info.truncated());
    }

    #[test]
    fn device_table_is_bounded_and_typed() {
        let mut info = BootInfo::new(Arch::Arm64, BootProtocol::DeviceTree);
        for index in 0..MAX_DEVICES {
            assert!(info.push_device(DeviceInfo::new(
                DeviceKind::VirtioMmio,
                0x0a00_0000 + (index as u64) * 0x200,
                0x200,
                48 + index as u32,
            )));
        }
        assert_eq!(info.devices().len(), MAX_DEVICES);
        assert_eq!(info.devices()[0].kind, DeviceKind::VirtioMmio);
        assert_eq!(info.devices()[0].mmio_base, 0x0a00_0000);
        assert_eq!(info.devices()[0].irq, 48);
        assert!(!info.push_device(DeviceInfo::EMPTY));
        assert!(info.devices_truncated);
        assert!(info.truncated());
    }

    #[test]
    fn parser_can_mark_pre_capacity_truncation() {
        let mut info = BootInfo::new(Arch::X86_64, BootProtocol::Pvh);
        info.note_memory_truncation();
        info.note_module_truncation();
        assert!(info.memory_map_truncated);
        assert!(info.modules_truncated);
        assert!(info.truncated());
    }

    #[test]
    fn command_line_truncates_and_strips_nul() {
        let mut info = BootInfo::new(Arch::Arm32, BootProtocol::DeviceTree);
        let long = [b'a'; MAX_CMDLINE + 4];
        assert!(info.set_command_line(&long));
        assert_eq!(info.command_line.len(), MAX_CMDLINE);
        assert!(!info.set_command_line(b"console=ttyS0\0"));
        assert_eq!(info.command_line.as_str(), "console=ttyS0");
    }

    #[test]
    fn usable_memory_sums_only_usable_regions() {
        let mut info = BootInfo::new(Arch::X86_64, BootProtocol::Multiboot2);
        info.push_memory(MemoryRegion::new(0, 0x9fc00, MemoryKind::Usable));
        info.push_memory(MemoryRegion::new(0x100000, 0x7ee0000, MemoryKind::Usable));
        info.push_memory(MemoryRegion::new(0x80000000, 0x1000, MemoryKind::Reserved));
        assert_eq!(info.usable_memory_bytes(), 0x9fc00 + 0x7ee0000);
        assert_eq!(info.usable_memory_bytes() % 1024, 0);
    }

    #[test]
    fn standard_memory_types_map() {
        assert_eq!(MemoryKind::from_standard_type(1), MemoryKind::Usable);
        assert_eq!(MemoryKind::from_standard_type(2), MemoryKind::Reserved);
        assert_eq!(
            MemoryKind::from_standard_type(3),
            MemoryKind::AcpiReclaimable
        );
        assert_eq!(MemoryKind::from_standard_type(4), MemoryKind::AcpiNvs);
        assert_eq!(MemoryKind::from_standard_type(5), MemoryKind::Bad);
        assert_eq!(MemoryKind::from_standard_type(99), MemoryKind::Unknown);
    }
}
