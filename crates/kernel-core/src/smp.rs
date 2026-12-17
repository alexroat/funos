//! Per-CPU and IPI foundations for the SMP-ready M2 design (ADR-0009).
//!
//! Secondary cores are not started until the M3.5 gate, but CPU identities,
//! pending-IPI state, and the kind taxonomy are defined now so per-CPU
//! scheduler/timer and shootdown code do not have to invent them later.

use core::sync::atomic::{AtomicU32, Ordering};

pub const MAX_CPUS: usize = funos_abi::MAX_CPUS;

/// A validated CPU index. Only the boot CPU exists in M2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuId(u8);

impl CpuId {
    pub const BOOT: CpuId = CpuId(0);

    pub fn new(index: u8) -> Option<CpuId> {
        if (index as usize) < MAX_CPUS {
            Some(CpuId(index))
        } else {
            None
        }
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Reasons another CPU may be interrupted. Hardware delivery consumes the
/// matching pending bit; the software queue exists before secondary cores do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpiKind {
    Reschedule,
    TlbShootdown,
    FunctionCall,
}

impl IpiKind {
    pub const fn mask(self) -> u32 {
        1u32 << (self as u32)
    }
}

/// Per-CPU pending IPI bits. Posting is atomic; taking returns and clears the
/// whole mask for one CPU.
pub struct PendingIpis {
    pending: [AtomicU32; MAX_CPUS],
}

impl PendingIpis {
    pub const fn new() -> PendingIpis {
        PendingIpis {
            pending: [
                AtomicU32::new(0),
                AtomicU32::new(0),
                AtomicU32::new(0),
                AtomicU32::new(0),
            ],
        }
    }

    pub fn post(&self, target: CpuId, kind: IpiKind) -> bool {
        let bit = kind.mask();
        self.pending[target.index()].fetch_or(bit, Ordering::AcqRel) & bit == 0
    }

    pub fn take(&self, cpu: CpuId) -> u32 {
        self.pending[cpu.index()].swap(0, Ordering::AcqRel)
    }

    /// Atomically take one pending IPI kind for a CPU.
    pub fn take_kind(&self, cpu: CpuId, kind: IpiKind) -> bool {
        let bit = kind.mask();
        self.pending[cpu.index()].fetch_and(!bit, Ordering::AcqRel) & bit != 0
    }

    pub fn is_pending(&self, cpu: CpuId, kind: IpiKind) -> bool {
        self.pending[cpu.index()].load(Ordering::Acquire) & kind.mask() != 0
    }
}

impl Default for PendingIpis {
    fn default() -> PendingIpis {
        PendingIpis::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{CpuId, IpiKind, PendingIpis, MAX_CPUS};

    #[test]
    fn cpu_ids_are_validated() {
        assert_eq!(CpuId::BOOT.index(), 0);
        assert_eq!(CpuId::new(0), Some(CpuId::BOOT));
        assert_eq!(
            CpuId::new((MAX_CPUS - 1) as u8).unwrap().index(),
            MAX_CPUS - 1
        );
        assert!(CpuId::new(MAX_CPUS as u8).is_none());
    }

    #[test]
    fn pending_ipis_are_per_cpu() {
        let router = PendingIpis::new();
        let cpu1 = CpuId::new(1).unwrap();
        let cpu2 = CpuId::new(2).unwrap();
        assert!(router.post(cpu1, IpiKind::Reschedule));
        assert!(!router.post(cpu1, IpiKind::Reschedule));
        assert!(router.post(cpu1, IpiKind::TlbShootdown));
        assert!(router.post(cpu2, IpiKind::FunctionCall));
        assert!(router.post(cpu2, IpiKind::TlbShootdown));
        assert!(router.take_kind(cpu2, IpiKind::TlbShootdown));
        assert!(!router.take_kind(cpu2, IpiKind::TlbShootdown));
        assert!(router.is_pending(cpu1, IpiKind::Reschedule));
        assert!(router.is_pending(cpu1, IpiKind::TlbShootdown));
        assert!(router.is_pending(cpu2, IpiKind::FunctionCall));
        assert!(!router.is_pending(cpu2, IpiKind::Reschedule));
        let mask = router.take(cpu1);
        assert_eq!(
            mask,
            IpiKind::Reschedule.mask() | IpiKind::TlbShootdown.mask()
        );
        assert_eq!(router.take(cpu1), 0);
        assert!(router.is_pending(cpu2, IpiKind::FunctionCall));
    }

    #[test]
    fn ipi_kinds_have_distinct_bits() {
        assert_eq!(IpiKind::Reschedule.mask(), 1);
        assert_eq!(IpiKind::TlbShootdown.mask(), 2);
        assert_eq!(IpiKind::FunctionCall.mask(), 4);
    }
}
