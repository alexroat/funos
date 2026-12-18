//! Per-device GIC SPI routing and user-space IRQ wait/ack state.
//!
//! The IRQ handler never takes scheduler/process/capability/object locks from
//! the object domain. It takes only `DEVICE_IRQS`, masks the SPI, records a
//! pending event, and wakes the registered waiter through the scheduler. The
//! process-side wait/ack paths hold `CAPS[p] -> OBJECTS` and then
//! `DEVICE_IRQS`; device-object teardown also holds `OBJECTS` before
//! `DEVICE_IRQS`. No path takes these locks in the opposite order.

use funos_abi::{Error, SysResult, MAX_DEVICES};
use funos_kernel_core::sched::ThreadId;

use crate::process::Blockable;
use crate::sync::IrqLock;

#[derive(Clone, Copy)]
struct IrqEntry {
    active: bool,
    intid: u32,
    pending: bool,
    waiter: Option<ThreadId>,
}

impl IrqEntry {
    const fn new() -> IrqEntry {
        IrqEntry {
            active: false,
            intid: 0,
            pending: false,
            waiter: None,
        }
    }
}

static DEVICE_IRQS: IrqLock<[IrqEntry; MAX_DEVICES]> = IrqLock::new([IrqEntry::new(); MAX_DEVICES]);

/// Reserve the GIC SPI for a claimed Device object. The SPI stays disabled
/// until a driver waits for it.
pub fn claim(index: usize, intid: u32) -> bool {
    #[cfg(target_arch = "aarch64")]
    if intid < 32 || intid >= 1020 {
        return false;
    }
    #[cfg(target_arch = "x86_64")]
    if intid >= 16 {
        return false;
    }
    let mut table = DEVICE_IRQS.lock();
    let entry = match table.get_mut(index) {
        Some(entry) => entry,
        None => return false,
    };
    if entry.active {
        return false;
    }
    #[cfg(target_arch = "aarch64")]
    {
        crate::arch::disable_device_spi(intid);
        crate::arch::clear_device_spi_pending(intid);
    }
    #[cfg(target_arch = "x86_64")]
    {
        crate::arch::pic_mask_irq(intid);
    }
    *entry = IrqEntry {
        active: true,
        intid,
        pending: false,
        waiter: None,
    };
    true
}

/// Release the route when the Device object reaches its final reference.
pub fn release(index: usize) {
    let waiter = {
        let mut table = DEVICE_IRQS.lock();
        let entry = match table.get_mut(index) {
            Some(entry) => entry,
            None => return,
        };
        if !entry.active {
            return;
        }
        let intid = entry.intid;
        #[cfg(target_arch = "aarch64")]
        {
            crate::arch::disable_device_spi(intid);
            crate::arch::clear_device_spi_pending(intid);
        }
        #[cfg(target_arch = "x86_64")]
        {
            crate::arch::pic_mask_irq(intid);
        }
        let waiter = entry.waiter.take();
        *entry = IrqEntry::new();
        waiter
    };
    if let Some(waiter) = waiter {
        let _ = crate::sched::wake_thread(waiter);
    }
}

/// Wait for the device IRQ. `waiter` is present for a blocking wait; the SPI is
/// enabled only while a waiter is registered. A non-blocking call reports
/// `WouldBlock` when no event is pending.
pub fn wait(index: usize, cpu: usize, waiter: Option<ThreadId>) -> SysResult<Blockable<()>> {
    let _ = cpu;
    let mut table = DEVICE_IRQS.lock();
    let entry = table.get_mut(index).ok_or(Error::NotFound)?;
    if !entry.active {
        return Err(Error::NotFound);
    }
    if entry.pending {
        entry.pending = false;
        return Ok(Blockable::Ready(()));
    }
    match waiter {
        Some(thread) => {
            if entry.waiter.is_some() {
                return Err(Error::Busy);
            }
            let intid = entry.intid;
            entry.waiter = Some(thread);
            #[cfg(target_arch = "aarch64")]
            crate::arch::enable_device_spi(intid, cpu);
            #[cfg(target_arch = "x86_64")]
            crate::arch::pic_unmask_irq(intid);
            Ok(Blockable::Blocked)
        }
        None => Err(Error::WouldBlock),
    }
}

/// Acknowledge a serviced device interrupt: clear the GIC pending bit and keep
/// the SPI disabled until the next wait. The driver has already cleared the
/// device-side interrupt before calling this.
pub fn ack(index: usize) -> SysResult<()> {
    let table = DEVICE_IRQS.lock();
    let entry = table.get(index).ok_or(Error::NotFound)?;
    if !entry.active {
        return Err(Error::NotFound);
    }
    let intid = entry.intid;
    #[cfg(target_arch = "aarch64")]
    {
        crate::arch::clear_device_spi_pending(intid);
        crate::arch::disable_device_spi(intid);
    }
    #[cfg(target_arch = "x86_64")]
    {
        // PCI INTx lines can be shared. Leave the line enabled after an ack so
        // another device's registered waiter is not starved; the PIC handler
        // masks again on the next delivery.
        let _ = crate::arch::pic_unmask_irq(intid);
    }
    Ok(())
}

/// Called from the GIC dispatch path for an SPI. The GIC interrupt has already
/// been acknowledged/EOI'd by the arch entry. Mask this SPI, mark the device
/// pending, and wake its waiter. Returns true when the SPI belongs to a claimed
/// device.
#[cfg(target_arch = "aarch64")]
pub fn handle_spi(intid: u32) -> bool {
    let mut table = DEVICE_IRQS.lock();
    for entry in table.iter_mut() {
        if entry.active && entry.intid == intid {
            crate::arch::disable_device_spi(intid);
            entry.pending = true;
            if let Some(waiter) = entry.waiter.take() {
                let _ = crate::sched::wake_thread(waiter);
            }
            return true;
        }
    }
    false
}

/// Called from the x86_64 PIC dispatch path for a legacy PCI INTx line. The
/// PIC has already been acknowledged/EOI'd by the arch entry. Mask this line,
/// mark the device pending, and wake its waiter. Returns true when the line
/// belongs to a claimed device.
#[cfg(target_arch = "x86_64")]
pub fn handle_irq_line(irq: u32) -> bool {
    let mut table = DEVICE_IRQS.lock();
    let mut handled = false;
    for entry in table.iter_mut() {
        if entry.active && entry.intid == irq {
            crate::arch::pic_mask_irq(irq);
            entry.pending = true;
            handled = true;
            if let Some(waiter) = entry.waiter.take() {
                let _ = crate::sched::wake_thread(waiter);
            }
        }
    }
    handled
}

/// Self-test helper: enable a claimed SPI, read back the distributor enable and
/// target state, then restore the disabled/cleared state.
#[cfg(target_arch = "aarch64")]
pub fn test_gic(index: usize, cpu: usize) -> bool {
    let intid = {
        let table = DEVICE_IRQS.lock();
        match table.get(index) {
            Some(entry) if entry.active => entry.intid,
            _ => return false,
        }
    };
    crate::arch::enable_device_spi(intid, cpu);
    let enabled = crate::arch::device_spi_enabled(intid);
    let target = crate::arch::device_spi_target(intid);
    crate::arch::disable_device_spi(intid);
    crate::arch::clear_device_spi_pending(intid);
    // QEMU's uniprocessor GICv2 implements ITARGETSR as RAZ/WI. Multi-CPU
    // configurations must return the target CPU mask we programmed.
    let target_ok = if crate::percpu::online_count() > 1 {
        target == Some(1u8 << cpu)
    } else {
        true
    };
    enabled == Some(true) && target_ok
}

/// Test-only software injection used by the kernel self-test to exercise the
/// pending/ack state machine before a VirtIO driver can generate a real IRQ.
pub fn inject_for_test(index: usize) -> bool {
    let intid = {
        let table = DEVICE_IRQS.lock();
        match table.get(index) {
            Some(entry) if entry.active => entry.intid,
            _ => return false,
        }
    };
    #[cfg(target_arch = "aarch64")]
    {
        handle_spi(intid)
    }
    #[cfg(target_arch = "x86_64")]
    {
        handle_irq_line(intid)
    }
}
