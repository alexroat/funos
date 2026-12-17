//! Kernel process table, capability spaces, and M3.2 IPC object state.
//!
//! This module is the first kernel-side wiring of the host-tested capability
//! and object models. It is intentionally fixed-capacity: processes, global
//! objects, capabilities per process, and endpoint objects are bounded pools.
//! Capacity policy can become dynamic once a slab allocator exists.

use funos_abi::{Badge, Error, Handle, Rights, SysResult};
use funos_kernel_core::ipc::Endpoint;
use funos_kernel_core::object::{ObjectKind, ObjectTable};
use funos_kernel_core::process::ProcessTable;

use crate::sync::IrqLock;

const MAX_OBJECTS: usize = 64;
const MAX_PROCESSES: usize = 16;
const CAPS_PER_PROCESS: usize = 32;
const MAX_ENDPOINTS: usize = 16;
const ENDPOINT_QUEUE: usize = 8;
const ENDPOINT_WAITERS: usize = 8;

const ENDPOINT_CREATOR_RIGHTS: Rights = Rights::SEND
    .union(Rights::RECV)
    .union(Rights::DUPLICATE)
    .union(Rights::MANAGE);

struct KernelState {
    objects: ObjectTable<MAX_OBJECTS>,
    processes: ProcessTable<MAX_PROCESSES, CAPS_PER_PROCESS>,
    endpoints: [Endpoint<ENDPOINT_QUEUE, ENDPOINT_WAITERS>; MAX_ENDPOINTS],
    endpoint_used: u32,
}

impl KernelState {
    fn new() -> KernelState {
        KernelState {
            objects: ObjectTable::new(),
            processes: ProcessTable::new(),
            endpoints: [(); MAX_ENDPOINTS]
                .map(|_| Endpoint::<ENDPOINT_QUEUE, ENDPOINT_WAITERS>::new()),
            endpoint_used: 0,
        }
    }

    fn create_endpoint(&mut self, process: usize) -> SysResult<Handle> {
        let KernelState {
            objects,
            processes,
            endpoint_used,
            ..
        } = self;

        let mut index = 0usize;
        while index < MAX_ENDPOINTS {
            if *endpoint_used & (1u32 << index) == 0 {
                break;
            }
            index += 1;
        }
        if index == MAX_ENDPOINTS {
            return Err(Error::OutOfMemory);
        }
        *endpoint_used |= 1u32 << index;

        let caps = match processes.caps_mut(process) {
            Some(caps) => caps,
            None => {
                *endpoint_used &= !(1u32 << index);
                return Err(Error::NotFound);
            }
        };
        let result = caps.create(
            objects,
            ObjectKind::Endpoint,
            index,
            ENDPOINT_CREATOR_RIGHTS,
            Badge::NONE,
        );
        if result.is_err() {
            *endpoint_used &= !(1u32 << index);
        }
        result
    }

    fn duplicate_cap(
        &mut self,
        process: usize,
        handle: Handle,
        rights: Rights,
    ) -> SysResult<Handle> {
        let KernelState {
            objects, processes, ..
        } = self;
        let caps = processes.caps_mut(process).ok_or(Error::NotFound)?;
        caps.duplicate(objects, handle, rights)
    }

    fn revoke_cap(&mut self, process: usize, handle: Handle) -> SysResult<()> {
        let KernelState {
            objects,
            processes,
            endpoints,
            endpoint_used,
        } = self;

        let object_id = processes
            .caps(process)
            .ok_or(Error::NotFound)?
            .lookup(handle, Rights::EMPTY)?
            .object();
        let info = objects.lookup(object_id)?;
        let kind = info.kind();
        let payload = info.object();

        processes
            .caps_mut(process)
            .ok_or(Error::NotFound)?
            .revoke(objects, handle)?;

        if kind == ObjectKind::Endpoint
            && matches!(objects.lookup(object_id), Err(Error::StaleHandle))
        {
            if payload < MAX_ENDPOINTS {
                endpoints[payload] = Endpoint::<ENDPOINT_QUEUE, ENDPOINT_WAITERS>::new();
                *endpoint_used &= !(1u32 << payload);
            }
        }
        Ok(())
    }
}

static KERNEL: IrqLock<Option<KernelState>> = IrqLock::new(None);

pub fn init() {
    let mut kernel = KERNEL.lock();
    *kernel = Some(KernelState::new());
}

pub fn create_process() -> Option<usize> {
    let mut kernel = KERNEL.lock();
    kernel.as_mut()?.processes.create()
}

pub fn destroy_process(process: usize) -> bool {
    let mut kernel = KERNEL.lock();
    match kernel.as_mut() {
        Some(state) => state.processes.destroy(process, &mut state.objects),
        None => false,
    }
}

pub fn create_endpoint(process: usize) -> SysResult<Handle> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .create_endpoint(process)
}

pub fn duplicate_cap(process: usize, handle: Handle, rights: Rights) -> SysResult<Handle> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .duplicate_cap(process, handle, rights)
}

pub fn revoke_cap(process: usize, handle: Handle) -> SysResult<()> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .revoke_cap(process, handle)
}
