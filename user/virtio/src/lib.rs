//! Small no_std virtio-mmio modern transport and split-virtqueue helpers.
//!
//! This is a user-space transport library: it owns only register access,
//! feature negotiation, queue setup, and descriptor/ring bookkeeping. It does
//! not allocate memory, poll for completion, or acknowledge device interrupts;
//! callers provide physically addressed DMA buffers and drive the device IRQ
//! path through the kernel's Device capability.

#![no_std]

pub const MMIO_MAGIC: u32 = 0x7472_6976;
pub const MMIO_VERSION_MODERN: u32 = 2;
pub const MMIO_VENDOR_QEMU: u32 = 0x554d_4551;

const REG_MAGIC: u64 = 0x000;
const REG_VERSION: u64 = 0x004;
const REG_DEVICE_ID: u64 = 0x008;
const REG_VENDOR_ID: u64 = 0x00c;
const REG_DEVICE_FEATURES: u64 = 0x010;
const REG_DEVICE_FEATURES_SEL: u64 = 0x014;
const REG_DRIVER_FEATURES: u64 = 0x020;
const REG_DRIVER_FEATURES_SEL: u64 = 0x024;
const REG_QUEUE_SEL: u64 = 0x030;
const REG_QUEUE_NUM_MAX: u64 = 0x034;
const REG_QUEUE_NUM: u64 = 0x038;
const REG_QUEUE_READY: u64 = 0x044;
const REG_QUEUE_NOTIFY: u64 = 0x050;
const REG_INTERRUPT_STATUS: u64 = 0x060;
const REG_INTERRUPT_ACK: u64 = 0x064;
const REG_STATUS: u64 = 0x070;
const REG_QUEUE_DESC_LOW: u64 = 0x080;
const REG_QUEUE_DESC_HIGH: u64 = 0x084;
const REG_QUEUE_AVAIL_LOW: u64 = 0x090;
const REG_QUEUE_AVAIL_HIGH: u64 = 0x094;
const REG_QUEUE_USED_LOW: u64 = 0x0a0;
const REG_QUEUE_USED_HIGH: u64 = 0x0a4;
const REG_CONFIG: u64 = 0x100;

pub const STATUS_ACKNOWLEDGE: u32 = 1;
pub const STATUS_DRIVER: u32 = 2;
pub const STATUS_DRIVER_OK: u32 = 4;
pub const STATUS_FEATURES_OK: u32 = 8;
pub const STATUS_DEVICE_NEEDS_RESET: u32 = 64;
pub const STATUS_FAILED: u32 = 128;
pub const VIRTIO_F_VERSION_1_HIGH_BIT: u32 = 1;
pub const INTERRUPT_VRING: u32 = 1;

pub const DESC_F_NEXT: u16 = 1;
pub const DESC_F_WRITE: u16 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    BadMagic,
    BadVersion,
    BadDevice,
    Features,
    Status,
    Queue,
}

pub type Result<T> = core::result::Result<T, Error>;

#[cfg(target_arch = "aarch64")]
fn fence() {
    // SAFETY: ordering normal-memory ring updates against device MMIO access.
    unsafe {
        core::arch::asm!("dsb sy", options(nostack, preserves_flags));
    }
}

#[cfg(target_arch = "x86_64")]
fn fence() {
    // SAFETY: serialising normal-memory ring updates against device MMIO access.
    unsafe {
        core::arch::asm!("mfence", options(nostack, preserves_flags));
    }
}

pub struct Mmio {
    base: u64,
}

impl Mmio {
    pub const fn new(base: u64) -> Mmio {
        Mmio { base }
    }

    pub fn base(&self) -> u64 {
        self.base
    }

    pub fn read32(&self, offset: u64) -> u32 {
        // SAFETY: the device MMIO page was mapped by the kernel for this Device
        // capability and offsets are fixed virtio-mmio registers.
        unsafe { ((self.base + offset) as *const u32).read_volatile() }
    }

    pub fn write32(&self, offset: u64, value: u32) {
        // SAFETY: same mapped-MMIO contract as read32.
        unsafe { ((self.base + offset) as *mut u32).write_volatile(value) }
    }

    pub fn magic(&self) -> u32 {
        self.read32(REG_MAGIC)
    }

    pub fn version(&self) -> u32 {
        self.read32(REG_VERSION)
    }

    pub fn device_id(&self) -> u32 {
        self.read32(REG_DEVICE_ID)
    }

    pub fn vendor_id(&self) -> u32 {
        self.read32(REG_VENDOR_ID)
    }

    pub fn status(&self) -> u32 {
        self.read32(REG_STATUS)
    }

    pub fn set_status(&self, value: u32) {
        self.write32(REG_STATUS, value);
    }

    pub fn add_status(&self, value: u32) {
        self.set_status(self.status() | value);
    }

    pub fn reset(&self) {
        self.set_status(0);
        let mut spins = 0u32;
        while self.status() != 0 && spins < 100_000 {
            spins += 1;
        }
    }

    pub fn device_features(&self, selector: u32) -> u32 {
        self.write32(REG_DEVICE_FEATURES_SEL, selector);
        self.read32(REG_DEVICE_FEATURES)
    }

    pub fn driver_features(&self, selector: u32, value: u32) {
        self.write32(REG_DRIVER_FEATURES_SEL, selector);
        self.write32(REG_DRIVER_FEATURES, value);
    }

    /// Reset and negotiate the modern transport. Only `VIRTIO_F_VERSION_1`
    /// and the requested low feature bits are accepted; requested bits the
    /// device does not offer are ignored.
    pub fn initialize_with_features(&self, expected_device: u32, features_low: u32) -> Result<()> {
        if self.magic() != MMIO_MAGIC {
            return Err(Error::BadMagic);
        }
        if self.version() != MMIO_VERSION_MODERN {
            return Err(Error::BadVersion);
        }
        if self.device_id() != expected_device {
            return Err(Error::BadDevice);
        }
        self.reset();
        self.set_status(STATUS_ACKNOWLEDGE | STATUS_DRIVER);
        let features_high = self.device_features(1);
        if features_high & VIRTIO_F_VERSION_1_HIGH_BIT == 0 {
            return Err(Error::Features);
        }
        let available_low = self.device_features(0);
        self.driver_features(0, features_low & available_low);
        self.driver_features(1, VIRTIO_F_VERSION_1_HIGH_BIT);
        self.add_status(STATUS_FEATURES_OK);
        if self.status() & STATUS_FEATURES_OK == 0 {
            return Err(Error::Features);
        }
        Ok(())
    }

    pub fn setup_queue(
        &self,
        index: u32,
        qnum: u16,
        desc_pa: u64,
        avail_pa: u64,
        used_pa: u64,
    ) -> Result<()> {
        if qnum == 0 || !qnum.is_power_of_two() {
            return Err(Error::Queue);
        }
        self.write32(REG_QUEUE_SEL, index);
        if self.read32(REG_QUEUE_NUM_MAX) < qnum as u32 {
            return Err(Error::Queue);
        }
        self.write32(REG_QUEUE_NUM, qnum as u32);
        self.write32(REG_QUEUE_DESC_LOW, desc_pa as u32);
        self.write32(REG_QUEUE_DESC_HIGH, (desc_pa >> 32) as u32);
        self.write32(REG_QUEUE_AVAIL_LOW, avail_pa as u32);
        self.write32(REG_QUEUE_AVAIL_HIGH, (avail_pa >> 32) as u32);
        self.write32(REG_QUEUE_USED_LOW, used_pa as u32);
        self.write32(REG_QUEUE_USED_HIGH, (used_pa >> 32) as u32);
        self.write32(REG_QUEUE_READY, 1);
        Ok(())
    }

    pub fn driver_ok(&self) {
        self.add_status(STATUS_DRIVER_OK);
    }

    pub fn notify(&self, queue_index: u32) {
        fence();
        self.write32(REG_QUEUE_NOTIFY, queue_index);
    }

    pub fn interrupt_status(&self) -> u32 {
        self.read32(REG_INTERRUPT_STATUS)
    }

    pub fn interrupt_ack(&self, value: u32) {
        self.write32(REG_INTERRUPT_ACK, value);
    }

    pub fn config_read32(&self, offset: u64) -> u32 {
        self.read32(REG_CONFIG + offset)
    }

    pub fn config_write32(&self, offset: u64, value: u32) {
        self.write32(REG_CONFIG + offset, value);
    }
}

const PCI_COMMON_DEVICE_FEATURE_SELECT: u64 = 0;
const PCI_COMMON_DEVICE_FEATURE: u64 = 4;
const PCI_COMMON_GUEST_FEATURE_SELECT: u64 = 8;
const PCI_COMMON_GUEST_FEATURE: u64 = 12;
const PCI_COMMON_MSIX_CONFIG: u64 = 16;
const PCI_COMMON_DEVICE_STATUS: u64 = 20;
const PCI_COMMON_QUEUE_SELECT: u64 = 22;
const PCI_COMMON_QUEUE_SIZE: u64 = 24;
const PCI_COMMON_QUEUE_MSIX_VECTOR: u64 = 26;
const PCI_COMMON_QUEUE_ENABLE: u64 = 28;
const PCI_COMMON_QUEUE_NOTIFY_OFF: u64 = 30;
const PCI_COMMON_QUEUE_DESC_LO: u64 = 32;
const PCI_COMMON_QUEUE_DESC_HI: u64 = 36;
const PCI_COMMON_QUEUE_AVAIL_LO: u64 = 40;
const PCI_COMMON_QUEUE_AVAIL_HI: u64 = 44;
const PCI_COMMON_QUEUE_USED_LO: u64 = 48;
const PCI_COMMON_QUEUE_USED_HI: u64 = 52;

/// Configuration derived from the kernel DeviceDescription for a virtio-pci
/// modern BAR. Passing this by reference keeps the transport constructor small.
#[derive(Clone, Copy)]
pub struct PciConfig {
    pub base: u64,
    pub device_id: u32,
    pub common_offset: u64,
    pub isr_offset: u64,
    pub device_offset: u64,
    pub notify_offset: u64,
    pub notify_multiplier: u64,
    /// True when the kernel exposes a usable per-device interrupt route
    /// (GIC SPI on arm64, legacy PIC INTx on x86_64). If false, the service
    /// falls back to polling.
    pub irq_available: bool,
}

/// Modern virtio-pci transport (BAR regions mapped by the kernel). INTx is the
/// interrupt source for this transport; MSI-X is not enabled.
pub struct Pci {
    common_base: u64,
    isr_base: u64,
    device_base: u64,
    notify_base: u64,
    notify_multiplier: u64,
    irq_available: bool,
}

impl Pci {
    #[inline(never)]
    pub fn from_config(config: &PciConfig) -> Pci {
        Pci {
            common_base: config.base.wrapping_add(config.common_offset),
            isr_base: config.base.wrapping_add(config.isr_offset),
            device_base: config.base.wrapping_add(config.device_offset),
            notify_base: config.base.wrapping_add(config.notify_offset),
            notify_multiplier: config.notify_multiplier,
            irq_available: config.irq_available,
        }
    }

    fn read8(&self, offset: u64) -> u8 {
        // SAFETY: the modern BAR was mapped uncached for this Device capability.
        unsafe { ((self.common_base.wrapping_add(offset)) as *const u8).read_volatile() }
    }

    fn read16(&self, offset: u64) -> u16 {
        // SAFETY: same mapped-BAR contract as read8.
        unsafe { ((self.common_base.wrapping_add(offset)) as *const u16).read_volatile() }
    }

    fn read32(&self, offset: u64) -> u32 {
        // SAFETY: same mapped-BAR contract as read8.
        unsafe { ((self.common_base.wrapping_add(offset)) as *const u32).read_volatile() }
    }

    fn write8(&self, offset: u64, value: u8) {
        // SAFETY: same mapped-BAR contract as read8.
        unsafe { ((self.common_base.wrapping_add(offset)) as *mut u8).write_volatile(value) }
    }

    fn write16(&self, offset: u64, value: u16) {
        // SAFETY: same mapped-BAR contract as read8.
        unsafe { ((self.common_base.wrapping_add(offset)) as *mut u16).write_volatile(value) }
    }

    fn write32(&self, offset: u64, value: u32) {
        // SAFETY: same mapped-BAR contract as read8.
        unsafe { ((self.common_base.wrapping_add(offset)) as *mut u32).write_volatile(value) }
    }

    fn reset(&self) {
        self.write8(PCI_COMMON_DEVICE_STATUS, 0);
        let mut spins = 0u32;
        while self.read8(PCI_COMMON_DEVICE_STATUS) != 0 && spins < 100_000 {
            spins += 1;
        }
    }

    #[inline(never)]
    fn initialize_with_features(&self, features_low: u32) -> Result<()> {
        self.reset();
        self.write8(
            PCI_COMMON_DEVICE_STATUS,
            (STATUS_ACKNOWLEDGE | STATUS_DRIVER) as u8,
        );
        self.write32(PCI_COMMON_DEVICE_FEATURE_SELECT, 1);
        if self.read32(PCI_COMMON_DEVICE_FEATURE) & VIRTIO_F_VERSION_1_HIGH_BIT == 0 {
            return Err(Error::Features);
        }
        self.write32(PCI_COMMON_DEVICE_FEATURE_SELECT, 0);
        let available_low = self.read32(PCI_COMMON_DEVICE_FEATURE);
        self.write32(PCI_COMMON_GUEST_FEATURE_SELECT, 0);
        self.write32(PCI_COMMON_GUEST_FEATURE, features_low & available_low);
        self.write32(PCI_COMMON_GUEST_FEATURE_SELECT, 1);
        self.write32(PCI_COMMON_GUEST_FEATURE, VIRTIO_F_VERSION_1_HIGH_BIT);
        let status = self.read8(PCI_COMMON_DEVICE_STATUS) | STATUS_FEATURES_OK as u8;
        self.write8(PCI_COMMON_DEVICE_STATUS, status);
        if self.read8(PCI_COMMON_DEVICE_STATUS) & STATUS_FEATURES_OK as u8 == 0 {
            return Err(Error::Features);
        }
        self.write16(PCI_COMMON_MSIX_CONFIG, 0xffff);
        Ok(())
    }

    fn setup_queue(
        &self,
        index: u32,
        qnum: u16,
        desc_pa: u64,
        avail_pa: u64,
        used_pa: u64,
    ) -> Result<()> {
        if qnum == 0 || !qnum.is_power_of_two() {
            return Err(Error::Queue);
        }
        self.write16(PCI_COMMON_QUEUE_SELECT, index as u16);
        if self.read16(PCI_COMMON_QUEUE_SIZE) < qnum {
            return Err(Error::Queue);
        }
        self.write16(PCI_COMMON_QUEUE_SIZE, qnum);
        self.write16(PCI_COMMON_QUEUE_MSIX_VECTOR, 0xffff);
        self.write32(PCI_COMMON_QUEUE_DESC_LO, desc_pa as u32);
        self.write32(PCI_COMMON_QUEUE_DESC_HI, (desc_pa >> 32) as u32);
        self.write32(PCI_COMMON_QUEUE_AVAIL_LO, avail_pa as u32);
        self.write32(PCI_COMMON_QUEUE_AVAIL_HI, (avail_pa >> 32) as u32);
        self.write32(PCI_COMMON_QUEUE_USED_LO, used_pa as u32);
        self.write32(PCI_COMMON_QUEUE_USED_HI, (used_pa >> 32) as u32);
        self.write16(PCI_COMMON_QUEUE_ENABLE, 1);
        Ok(())
    }

    fn driver_ok(&self) {
        let status = self.read8(PCI_COMMON_DEVICE_STATUS) | STATUS_DRIVER_OK as u8;
        self.write8(PCI_COMMON_DEVICE_STATUS, status);
    }

    fn notify(&self, queue_index: u32) {
        self.write16(PCI_COMMON_QUEUE_SELECT, queue_index as u16);
        let notify_off = self.read16(PCI_COMMON_QUEUE_NOTIFY_OFF) as u64;
        fence();
        let address = self
            .notify_base
            .wrapping_add(notify_off.wrapping_mul(self.notify_multiplier));
        // SAFETY: notify capability address is inside the mapped BAR; the
        // common-config write helper must not add its base here.
        unsafe {
            (address as *mut u16).write_volatile(queue_index as u16);
        }
    }

    fn interrupt_status(&self) -> u32 {
        // SAFETY: ISR capability address is inside the mapped BAR.
        unsafe { (self.isr_base as *const u32).read_volatile() }
    }

    fn interrupt_ack(&self, value: u32) {
        // SAFETY: ISR capability address is inside the mapped BAR.
        unsafe { (self.isr_base as *mut u32).write_volatile(value) }
    }

    fn config_read32(&self, offset: u64) -> u32 {
        // SAFETY: device capability address is inside the mapped BAR.
        unsafe { (self.device_base.wrapping_add(offset) as *const u32).read_volatile() }
    }

    fn config_write32(&self, offset: u64, value: u32) {
        // SAFETY: device capability address is inside the mapped BAR.
        unsafe { (self.device_base.wrapping_add(offset) as *mut u32).write_volatile(value) }
    }
}

/// Transport selected from a DeviceDescription. Both variants expose the same
/// queue/feature/notification surface to the display and input services.
pub enum Transport {
    Mmio(Mmio),
    Pci(Pci),
}

impl Transport {
    pub fn mmio(base: u64, expected_device: u32) -> Result<Transport> {
        Self::mmio_features(base, expected_device, 0)
    }

    pub fn mmio_features(base: u64, expected_device: u32, features_low: u32) -> Result<Transport> {
        let mmio = Mmio::new(base);
        mmio.initialize_with_features(expected_device, features_low)?;
        Ok(Transport::Mmio(mmio))
    }

    pub fn pci(config: &PciConfig, expected_device: u32) -> Result<Transport> {
        Self::pci_features(config, expected_device, 0)
    }

    pub fn pci_features(
        config: &PciConfig,
        expected_device: u32,
        features_low: u32,
    ) -> Result<Transport> {
        if config.device_id != expected_device {
            return Err(Error::BadDevice);
        }
        let pci = Pci::from_config(config);
        pci.initialize_with_features(features_low)?;
        Ok(Transport::Pci(pci))
    }

    pub fn setup_queue(
        &self,
        index: u32,
        qnum: u16,
        desc_pa: u64,
        avail_pa: u64,
        used_pa: u64,
    ) -> Result<()> {
        match self {
            Transport::Mmio(mmio) => mmio.setup_queue(index, qnum, desc_pa, avail_pa, used_pa),
            Transport::Pci(pci) => pci.setup_queue(index, qnum, desc_pa, avail_pa, used_pa),
        }
    }

    pub fn driver_ok(&self) {
        match self {
            Transport::Mmio(mmio) => mmio.driver_ok(),
            Transport::Pci(pci) => pci.driver_ok(),
        }
    }

    pub fn notify(&self, queue_index: u32) {
        match self {
            Transport::Mmio(mmio) => mmio.notify(queue_index),
            Transport::Pci(pci) => pci.notify(queue_index),
        }
    }

    pub fn interrupt_status(&self) -> u32 {
        match self {
            Transport::Mmio(mmio) => mmio.interrupt_status(),
            Transport::Pci(pci) => pci.interrupt_status(),
        }
    }

    pub fn interrupt_ack(&self, value: u32) {
        match self {
            Transport::Mmio(mmio) => mmio.interrupt_ack(value),
            Transport::Pci(pci) => pci.interrupt_ack(value),
        }
    }

    pub fn config_read32(&self, offset: u64) -> u32 {
        match self {
            Transport::Mmio(mmio) => mmio.config_read32(offset),
            Transport::Pci(pci) => pci.config_read32(offset),
        }
    }

    pub fn config_write32(&self, offset: u64, value: u32) {
        match self {
            Transport::Mmio(mmio) => mmio.config_write32(offset, value),
            Transport::Pci(pci) => pci.config_write32(offset, value),
        }
    }

    pub fn is_pci(&self) -> bool {
        matches!(self, Transport::Pci(_))
    }

    /// True when this transport has no usable interrupt source and the
    /// service must poll the used ring.
    pub fn polls(&self) -> bool {
        match self {
            Transport::Mmio(_) => false,
            Transport::Pci(pci) => !pci.irq_available,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Buffer {
    pub va: u64,
    pub pa: u64,
    pub len: u32,
}

/// Split virtqueue with one in-flight descriptor chain at a time. The caller
/// must make `va` buffers contain the request data and keep them alive until
/// the used ring reports completion.
pub struct VirtQueue {
    qnum: u16,
    desc_va: u64,
    avail_va: u64,
    used_va: u64,
    avail_idx: u16,
    last_used: u16,
    in_flight: bool,
}

impl VirtQueue {
    pub const fn new(qnum: u16, desc_va: u64, avail_va: u64, used_va: u64) -> VirtQueue {
        VirtQueue {
            qnum,
            desc_va,
            avail_va,
            used_va,
            avail_idx: 0,
            last_used: 0,
            in_flight: false,
        }
    }

    fn write16(address: u64, value: u16) {
        // SAFETY: queue ring memory is DMA-visible and owned by this queue.
        unsafe { (address as *mut u16).write_volatile(value) }
    }

    fn write32(address: u64, value: u32) {
        // SAFETY: same contract as write16.
        unsafe { (address as *mut u32).write_volatile(value) }
    }

    fn write64(address: u64, value: u64) {
        // SAFETY: same contract as write16.
        unsafe { (address as *mut u64).write_volatile(value) }
    }

    fn read32(address: u64) -> u32 {
        // SAFETY: same contract as write16; used ring is written by the device.
        unsafe { (address as *const u32).read_volatile() }
    }

    fn read16(address: u64) -> u16 {
        // SAFETY: same contract as read32.
        unsafe { (address as *const u16).read_volatile() }
    }

    fn descriptor(&self, index: u16, pa: u64, len: u32, flags: u16, next: u16) {
        let address = self.desc_va + (index as u64) * 16;
        Self::write64(address, pa);
        Self::write32(address + 8, len);
        Self::write16(address + 12, flags);
        Self::write16(address + 14, next);
    }

    fn submit_head(&mut self, head: u16) {
        let slot = (self.avail_idx % self.qnum) as u64;
        Self::write16(self.avail_va + 4 + slot * 2, head);
        self.avail_idx = self.avail_idx.wrapping_add(1);
        Self::write16(self.avail_va + 2, self.avail_idx);
        fence();
        self.in_flight = true;
    }

    /// Submit a two-descriptor request/response chain at descriptor head 0.
    pub fn submit_two(&mut self, request: Buffer, response: Buffer) -> bool {
        if self.in_flight || self.qnum < 2 || request.len == 0 || response.len == 0 {
            return false;
        }
        self.descriptor(0, request.pa, request.len, DESC_F_NEXT, 1);
        self.descriptor(1, response.pa, response.len, DESC_F_WRITE, 0);
        self.submit_head(0);
        true
    }

    /// Submit a three-descriptor request/data/status chain at head 0.
    /// `second_writable` and `third_writable` mark device-written descriptors
    /// (virtio-blk uses a device-written data descriptor for reads and a
    /// device-written status byte for both reads and writes).
    pub fn submit_three(
        &mut self,
        first: Buffer,
        second: Buffer,
        third: Buffer,
        second_writable: bool,
        third_writable: bool,
    ) -> bool {
        if self.in_flight || self.qnum < 3 || first.len == 0 || second.len == 0 || third.len == 0 {
            return false;
        }
        let second_flags = DESC_F_NEXT | if second_writable { DESC_F_WRITE } else { 0 };
        let third_flags = if third_writable { DESC_F_WRITE } else { 0 };
        self.descriptor(0, first.pa, first.len, DESC_F_NEXT, 1);
        self.descriptor(1, second.pa, second.len, second_flags, 2);
        self.descriptor(2, third.pa, third.len, third_flags, 0);
        self.submit_head(0);
        true
    }

    /// Submit a one-descriptor buffer at descriptor head 0. Use
    /// `device_writable` for event buffers the device fills.
    pub fn submit_one(&mut self, buffer: Buffer, device_writable: bool) -> bool {
        if self.in_flight || buffer.len == 0 {
            return false;
        }
        let flags = if device_writable { DESC_F_WRITE } else { 0 };
        self.descriptor(0, buffer.pa, buffer.len, flags, 0);
        self.submit_head(0);
        true
    }

    pub fn in_flight(&self) -> bool {
        self.in_flight
    }

    pub fn used_index(&self) -> u16 {
        Self::read16(self.used_va + 2)
    }

    pub fn used_pending(&self) -> bool {
        self.used_index() != self.last_used
    }

    /// Consume one used-ring entry, returning `(descriptor_head, bytes_used)`.
    pub fn consume_used(&mut self) -> Option<(u32, u32)> {
        fence();
        if !self.used_pending() {
            return None;
        }
        let slot = (self.last_used % self.qnum) as u64;
        let id = Self::read32(self.used_va + 4 + slot * 8);
        let len = Self::read32(self.used_va + 8 + slot * 8);
        self.last_used = self.last_used.wrapping_add(1);
        self.in_flight = false;
        Some((id, len))
    }
}

/// Multi-buffer split virtqueue for devices that consume one descriptor per
/// report (for example virtio-input events). The caller pre-posts individual
/// device-writable buffers, consumes used entries, and re-posts each descriptor
/// after reading its event.
pub struct MultiQueue {
    qnum: u16,
    desc_va: u64,
    avail_va: u64,
    used_va: u64,
    avail_idx: u16,
    last_used: u16,
}

impl MultiQueue {
    pub const fn new(qnum: u16, desc_va: u64, avail_va: u64, used_va: u64) -> MultiQueue {
        MultiQueue {
            qnum,
            desc_va,
            avail_va,
            used_va,
            avail_idx: 0,
            last_used: 0,
        }
    }

    fn write16(address: u64, value: u16) {
        // SAFETY: queue ring memory is DMA-visible and owned by this queue.
        unsafe { (address as *mut u16).write_volatile(value) }
    }

    fn write32(address: u64, value: u32) {
        // SAFETY: same contract as write16.
        unsafe { (address as *mut u32).write_volatile(value) }
    }

    fn write64(address: u64, value: u64) {
        // SAFETY: same contract as write16.
        unsafe { (address as *mut u64).write_volatile(value) }
    }

    fn read32(address: u64) -> u32 {
        // SAFETY: the used ring is written by the device.
        unsafe { (address as *const u32).read_volatile() }
    }

    fn read16(address: u64) -> u16 {
        // SAFETY: same contract as read32.
        unsafe { (address as *const u16).read_volatile() }
    }

    fn descriptor(&self, index: u16, pa: u64, len: u32, flags: u16) {
        let address = self.desc_va + (index as u64) * 16;
        Self::write64(address, pa);
        Self::write32(address + 8, len);
        Self::write16(address + 12, flags);
        Self::write16(address + 14, 0);
    }

    /// Post one single-descriptor buffer at `index`, adding it to the
    /// available ring. Returns false for an invalid descriptor index or length.
    pub fn post_buffer(&mut self, index: u16, buffer: Buffer, device_writable: bool) -> bool {
        if index >= self.qnum || buffer.len == 0 {
            return false;
        }
        let flags = if device_writable { DESC_F_WRITE } else { 0 };
        self.descriptor(index, buffer.pa, buffer.len, flags);
        let slot = (self.avail_idx % self.qnum) as u64;
        Self::write16(self.avail_va + 4 + slot * 2, index);
        self.avail_idx = self.avail_idx.wrapping_add(1);
        Self::write16(self.avail_va + 2, self.avail_idx);
        fence();
        true
    }

    pub fn used_pending(&self) -> bool {
        Self::read16(self.used_va + 2) != self.last_used
    }

    /// Consume one used single-descriptor entry, returning `(descriptor, len)`.
    pub fn consume_used(&mut self) -> Option<(u32, u32)> {
        fence();
        if !self.used_pending() {
            return None;
        }
        let slot = (self.last_used % self.qnum) as u64;
        let id = Self::read32(self.used_va + 4 + slot * 8);
        let len = Self::read32(self.used_va + 8 + slot * 8);
        self.last_used = self.last_used.wrapping_add(1);
        Some((id, len))
    }
}
