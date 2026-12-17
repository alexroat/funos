//! Per-process capability-space table.
//!
//! Processes are fixed-capacity slots for the first M3 runtime. A process owns
//! only its capability space here; address spaces, threads, and exit status are
//! integrated with the kernel process/loader layer. All capabilities are
//! released when a process is destroyed.

#![forbid(unsafe_code)]

use funos_abi::SysResult;

use crate::cap::{CapRef, CapabilitySpace};
use crate::object::ObjectTable;

pub struct Process<const C: usize = 32> {
    active: bool,
    caps: CapabilitySpace<C>,
}

impl<const C: usize> Process<C> {
    pub const fn new() -> Process<C> {
        Process {
            active: false,
            caps: CapabilitySpace::new(),
        }
    }
}

pub struct ProcessTable<const P: usize = 8, const C: usize = 32> {
    processes: [Process<C>; P],
}

impl<const P: usize, const C: usize> ProcessTable<P, C> {
    pub fn new() -> ProcessTable<P, C> {
        ProcessTable {
            processes: [(); P].map(|_| Process::new()),
        }
    }

    /// Allocate the first inactive process slot.
    pub fn create(&mut self) -> Option<usize> {
        let mut index = 0usize;
        while index < P {
            if !self.processes[index].active {
                self.processes[index].active = true;
                return Some(index);
            }
            index += 1;
        }
        None
    }

    /// Release all capabilities and mark the process slot inactive. The slot
    /// can be reused; capability generations keep old handles stale.
    pub fn destroy<const O: usize>(&mut self, id: usize, objects: &mut ObjectTable<O>) -> bool {
        match self.processes.get_mut(id) {
            Some(process) if process.active => {
                process.caps.release_all(objects);
                process.active = false;
                true
            }
            _ => false,
        }
    }

    pub fn active(&self, id: usize) -> bool {
        self.processes
            .get(id)
            .map(|process| process.active)
            .unwrap_or(false)
    }

    pub fn caps(&self, id: usize) -> Option<&CapabilitySpace<C>> {
        self.processes
            .get(id)
            .filter(|process| process.active)
            .map(|process| &process.caps)
    }

    pub fn caps_mut(&mut self, id: usize) -> Option<&mut CapabilitySpace<C>> {
        self.processes
            .get_mut(id)
            .filter(|process| process.active)
            .map(|process| &mut process.caps)
    }

    pub fn lookup(
        &self,
        id: usize,
        handle: funos_abi::Handle,
        required: funos_abi::Rights,
    ) -> SysResult<CapRef> {
        self.caps(id)
            .ok_or(funos_abi::Error::NotFound)?
            .lookup(handle, required)
    }
}

impl<const P: usize, const C: usize> Default for ProcessTable<P, C> {
    fn default() -> ProcessTable<P, C> {
        ProcessTable::new()
    }
}

#[cfg(test)]
mod tests {
    use super::ProcessTable;
    use crate::object::{ObjectKind, ObjectTable};
    use funos_abi::{Badge, Error, Rights};

    #[test]
    fn process_create_reuse_and_capability_release() {
        let mut objects = ObjectTable::<8>::new();
        let mut processes = ProcessTable::<4, 8>::new();
        let process = processes.create().unwrap();
        assert!(processes.active(process));
        let handle = processes
            .caps_mut(process)
            .unwrap()
            .create(
                &mut objects,
                ObjectKind::Endpoint,
                1,
                Rights::READ,
                Badge::NONE,
            )
            .unwrap();
        assert!(processes.lookup(process, handle, Rights::READ).is_ok());
        assert!(processes.destroy(process, &mut objects));
        assert!(!processes.active(process));
        assert_eq!(
            processes.lookup(process, handle, Rights::READ),
            Err(Error::NotFound)
        );
        let reused = processes.create().unwrap();
        assert_eq!(reused, process);
        assert_eq!(
            processes.lookup(reused, handle, Rights::READ),
            Err(Error::StaleHandle)
        );
    }

    #[test]
    fn process_table_is_bounded() {
        let mut processes = ProcessTable::<2, 4>::new();
        assert!(processes.create().is_some());
        assert!(processes.create().is_some());
        assert!(processes.create().is_none());
    }
}
