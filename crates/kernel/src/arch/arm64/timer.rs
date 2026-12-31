//! QEMU virt GICv2 and ARM generic-timer support shared by the boot CPU
//! scheduler and secondary-CPU timer bring-up.

use core::arch::asm;

pub const TIMER_IRQ: u32 = 27;
pub const RESCHEDULE_SGI: u32 = 0;
const GIC_SPURIOUS: u32 = 1023;

const GICD_CTLR: u64 = 0x0000;
#[cfg(feature = "sched-smoke")]
const GICD_SGIR: u64 = 0x0f00;
const GICD_ISENABLER0: u64 = 0x0100;
const GICD_IGROUPR0: u64 = 0x0080;
const GICD_IPRIORITYR: u64 = 0x0400;
#[cfg(feature = "task-smoke")]
const GICD_ISENABLER: u64 = 0x0100;
#[cfg(feature = "task-smoke")]
const GICD_ICENABLER: u64 = 0x0180;
#[cfg(feature = "task-smoke")]
const GICD_ICPENDR: u64 = 0x0280;
#[cfg(feature = "task-smoke")]
const GICD_IGROUPR: u64 = 0x0080;
#[cfg(feature = "task-smoke")]
const GICD_ITARGETSR: u64 = 0x0800;
const GICC_CTLR: u64 = 0x0000;
const GICC_PMR: u64 = 0x0004;
const GICC_IAR: u64 = 0x000c;
const GICC_EOIR: u64 = 0x0010;

const GICD_BASE: u64 = crate::platform::board::GICD_BASE as u64;
const GICC_BASE: u64 = crate::platform::board::GICC_BASE as u64;

fn read32(address: u64) -> u32 {
    // SAFETY: GIC registers are mapped Device-nGnRnE in the kernel root.
    unsafe { (address as *const u32).read_volatile() }
}

fn write32(address: u64, value: u32) {
    // SAFETY: same Device mapping contract as read32.
    unsafe { (address as *mut u32).write_volatile(value) }
}

fn write8(address: u64, value: u8) {
    // SAFETY: GIC priority registers are byte-addressable in the mapped page.
    unsafe { (address as *mut u8).write_volatile(value) }
}

#[cfg(feature = "task-smoke")]
fn spi_register(intid: u32) -> Option<(u64, u32)> {
    if intid < 32 || intid >= 1020 {
        return None;
    }
    Some(((intid / 32) as u64, 1u32 << (intid % 32)))
}

#[cfg(feature = "task-smoke")]
fn gic_dsb() {
    // SAFETY: ordering GIC distributor writes before returning to the caller.
    unsafe {
        asm!("dsb sy", options(nostack, preserves_flags));
    }
}

/// Configure and enable one GICv2 SPI for a user-space driver. The SPI is
/// Group 0, priority 0x80, default level trigger, and targeted at `cpu`.
#[cfg(feature = "task-smoke")]
pub fn enable_device_spi(intid: u32, cpu: usize) {
    let (reg, bit) = match spi_register(intid) {
        Some(value) => value,
        None => return,
    };
    if cpu >= 8 {
        return;
    }
    let group = GICD_BASE + GICD_IGROUPR + reg * 4;
    write32(group, read32(group) & !bit);
    write8(GICD_BASE + GICD_IPRIORITYR + intid as u64, 0x80);
    let target_reg = GICD_BASE + GICD_ITARGETSR + (intid as u64 & !3);
    let shift = (intid % 4) * 8;
    let target = read32(target_reg) & !(0xffu32 << shift);
    write32(target_reg, target | ((1u32 << cpu) << shift));
    write32(GICD_BASE + GICD_ICPENDR + reg * 4, bit);
    write32(GICD_BASE + GICD_ISENABLER + reg * 4, bit);
    gic_dsb();
}

/// Disable one GICv2 SPI so it cannot retrigger while the driver services it.
#[cfg(feature = "task-smoke")]
pub fn disable_device_spi(intid: u32) {
    let (reg, bit) = match spi_register(intid) {
        Some(value) => value,
        None => return,
    };
    write32(GICD_BASE + GICD_ICENABLER + reg * 4, bit);
    gic_dsb();
}

/// Clear a GICv2 SPI's pending state.
#[cfg(feature = "task-smoke")]
pub fn clear_device_spi_pending(intid: u32) {
    let (reg, bit) = match spi_register(intid) {
        Some(value) => value,
        None => return,
    };
    write32(GICD_BASE + GICD_ICPENDR + reg * 4, bit);
    gic_dsb();
}

#[cfg(feature = "task-smoke")]
pub fn device_spi_enabled(intid: u32) -> Option<bool> {
    let (reg, bit) = spi_register(intid)?;
    Some(read32(GICD_BASE + GICD_ISENABLER + reg * 4) & bit != 0)
}

#[cfg(feature = "task-smoke")]
pub fn device_spi_target(intid: u32) -> Option<u8> {
    spi_register(intid)?;
    let target_reg = GICD_BASE + GICD_ITARGETSR + (intid as u64 & !3);
    let shift = (intid % 4) * 8;
    Some(((read32(target_reg) >> shift) & 0xff) as u8)
}

/// Enable Group 0 forwarding in the global distributor and configure the
/// calling CPU's banked timer PPI. GICv2 PPI enable/priority/group registers
/// are banked per CPU, so every AP must also call `init_local_ppi`.
pub fn init_distributor() {
    // QEMU's direct-boot EL1 is the platform secure state. Keep the timer PPI
    // in Group 0 and enable Group 0 in the distributor.
    init_local_ppi();
    write32(GICD_BASE + GICD_CTLR, 1);
}

/// Configure and enable the calling CPU's banked timer PPI.
pub fn init_local_ppi() {
    write32(GICD_BASE + GICD_IGROUPR0, 0);
    write8(GICD_BASE + GICD_IPRIORITYR + TIMER_IRQ as u64, 0x80);
    write8(GICD_BASE + GICD_IPRIORITYR + RESCHEDULE_SGI as u64, 0x80);
    write32(
        GICD_BASE + GICD_ISENABLER0,
        (1 << TIMER_IRQ) | (1 << RESCHEDULE_SGI),
    );
}

/// Enable this CPU's banked GICv2 CPU interface.
pub fn init_cpu_interface() {
    write32(GICC_BASE + GICC_PMR, 0xff);
    write32(GICC_BASE + GICC_CTLR, 1);
}

fn read_cntfrq() -> u64 {
    let value: u64;
    // SAFETY: CNTFRQ_EL0 is the architected counter frequency register.
    unsafe {
        asm!("mrs {0}, cntfrq_el0", out(reg) value, options(nomem, nostack, preserves_flags));
    }
    value
}

fn timer_interval() -> u64 {
    let frequency = read_cntfrq();
    let interval = frequency / 100;
    if interval == 0 {
        1
    } else {
        interval
    }
}

fn timer_rearm() {
    let interval = timer_interval();
    // SAFETY: CNTV_TVAL_EL0 programs the virtual timer visible to this EL1
    // guest. Writing it reloads the down-counter and clears the interrupt
    // condition. The virtual timer is the portable guest timer under HVF/KVM;
    // the physical timer may be trapped for the host.
    unsafe {
        asm!(
            "msr cntv_tval_el0, {0}",
            in(reg) interval,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Start this CPU's 100 Hz EL1 virtual timer with interrupts unmasked at the
/// timer device level. The caller must unmask IRQs in DAIF to receive PPI 27.
pub fn start_local_timer() {
    // SAFETY: CNTV_CTL_EL0 controls the EL1 virtual timer.
    unsafe {
        asm!(
            "msr cntv_ctl_el0, xzr",
            options(nomem, nostack, preserves_flags)
        );
    }
    timer_rearm();
    // ENABLE=1, IMASK=0.
    unsafe {
        asm!(
            "mov x0, #1",
            "msr cntv_ctl_el0, x0",
            out("x0") _,
            options(nomem, nostack, preserves_flags),
        );
    }
}

/// Acknowledge the current GIC interrupt and return the interrupt ID.
/// GICv2 GICC_IAR includes the source CPUID in bits [12:10] for SGIs, so the
/// raw value is written to EOIR but dispatch must compare only the 10-bit
/// interrupt ID. Spurious reads are returned without an EOI write.
pub fn acknowledge_irq() -> u32 {
    let raw = read32(GICC_BASE + GICC_IAR);
    if raw == GIC_SPURIOUS {
        return raw;
    }
    write32(GICC_BASE + GICC_EOIR, raw);
    raw & 0x3ff
}

/// Rearm this CPU's local timer after acknowledging its PPI.
pub fn rearm_local_timer() {
    timer_rearm();
}

/// Send a reschedule SGI to one CPU. SGIs are Group 0 and use the CPU
/// interface ID equal to the BootInfo CPU index on QEMU virt.
#[cfg(feature = "sched-smoke")]
pub fn send_reschedule_ipi(target_cpu: usize) {
    if target_cpu >= capax_abi::MAX_CPUS {
        return;
    }
    let target = (1u32 << target_cpu) << 16;
    write32(GICD_BASE + GICD_SGIR, target | RESCHEDULE_SGI);
    // SAFETY: ensure the distributor write is visible before the caller
    // continues; the target CPU's interrupt controller observes the SGI.
    unsafe {
        asm!("dsb ishst", options(nostack, preserves_flags));
    }
}
