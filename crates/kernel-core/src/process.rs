//! Per-process capability-space table and lifecycle state.
//!
//! Processes are fixed-capacity slots for the first M3 runtime. A process owns
//! its capability space, running/exited state, and exit code here; address
//! spaces and threads are integrated with the kernel process/loader layer. All
//! capabilities are released when a process is destroyed.

#![forbid(unsafe_code)]

use capax_abi::SysResult;

use crate::cap::{CapRef, CapabilitySpace};
use crate::object::ObjectTable;

/// Lifecycle state of an allocated process slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessState {
    Running,
    Exited,
}

pub struct Process<const C: usize = 32> {
    active: bool,
    state: ProcessState,
    exit_code: u32,
    caps: CapabilitySpace<C>,
}

impl<const C: usize> Process<C> {
    pub const fn new() -> Process<C> {
        Process {
            active: false,
            state: ProcessState::Running,
            exit_code: 0,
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
                let process = &mut self.processes[index];
                process.active = true;
                process.state = ProcessState::Running;
                process.exit_code = 0;
                // Fresh M3 processes expose fixed bootstrap handles at slots
                // 1 and 2 even when the process slot is reused.
                process.caps.reset_bootstrap_slots();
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
                process.state = ProcessState::Running;
                process.exit_code = 0;
                true
            }
            _ => false,
        }
    }

    /// Record a clean exit and its status. Only a running process can exit.
    pub fn mark_exited(&mut self, id: usize, code: u32) -> bool {
        match self.processes.get_mut(id) {
            Some(process) if process.active && process.state == ProcessState::Running => {
                process.state = ProcessState::Exited;
                process.exit_code = code;
                true
            }
            _ => false,
        }
    }

    /// Return the exit code once the process has exited.
    pub fn exit_code(&self, id: usize) -> Option<u32> {
        self.processes
            .get(id)
            .filter(|process| process.active && process.state == ProcessState::Exited)
            .map(|process| process.exit_code)
    }

    pub fn state(&self, id: usize) -> Option<ProcessState> {
        self.processes
            .get(id)
            .filter(|process| process.active)
            .map(|process| process.state)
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
        handle: capax_abi::Handle,
        required: capax_abi::Rights,
    ) -> SysResult<CapRef> {
        self.caps(id)
            .ok_or(capax_abi::Error::NotFound)?
            .lookup(handle, required)
    }
}

impl<const P: usize, const C: usize> Default for ProcessTable<P, C> {
    fn default() -> ProcessTable<P, C> {
        ProcessTable::new()
    }
}

impl<const C: usize> Default for Process<C> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::ProcessTable;
    use crate::object::{ObjectKind, ObjectTable};
    use capax_abi::{Badge, Error, Rights};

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
    fn process_exit_status_is_recorded() {
        let mut processes = ProcessTable::<2, 4>::new();
        let process = processes.create().unwrap();
        assert_eq!(processes.state(process), Some(super::ProcessState::Running));
        assert_eq!(processes.exit_code(process), None);
        assert!(processes.mark_exited(process, 42));
        assert_eq!(processes.state(process), Some(super::ProcessState::Exited));
        assert_eq!(processes.exit_code(process), Some(42));
        assert!(!processes.mark_exited(process, 7));
    }

    #[test]
    fn process_table_is_bounded() {
        let mut processes = ProcessTable::<2, 4>::new();
        assert!(processes.create().is_some());
        assert!(processes.create().is_some());
        assert!(processes.create().is_none());
    }
}
