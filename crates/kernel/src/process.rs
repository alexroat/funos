//! Kernel process table, capability spaces, and M3.2 IPC object state.
//!
//! This module is the first kernel-side wiring of the host-tested capability
//! and object models. It is intentionally fixed-capacity: processes, global
//! objects, capabilities per process, and endpoint objects are bounded pools.
//! Capacity policy can become dynamic once a slab allocator exists.

use funos_abi::{Badge, Error, Handle, Message, Rights, SysResult};
use funos_kernel_core::ipc::{Endpoint, Notification, ReceivedMessage};
use funos_kernel_core::object::{ObjectKind, ObjectTable};
use funos_kernel_core::process::ProcessTable;

use crate::sync::IrqLock;

const MAX_OBJECTS: usize = 64;
const MAX_PROCESSES: usize = 16;
const CAPS_PER_PROCESS: usize = 32;
const MAX_ENDPOINTS: usize = 16;
const ENDPOINT_QUEUE: usize = 8;
const ENDPOINT_WAITERS: usize = 8;
const MAX_NOTIFICATIONS: usize = 16;
const NOTIFICATION_WAITERS: usize = 8;

const ENDPOINT_CREATOR_RIGHTS: Rights = Rights::SEND
    .union(Rights::RECV)
    .union(Rights::DUPLICATE)
    .union(Rights::MANAGE);
const NOTIFICATION_CREATOR_RIGHTS: Rights = Rights::WAIT
    .union(Rights::SIGNAL)
    .union(Rights::DUPLICATE)
    .union(Rights::MANAGE);

struct KernelState {
    objects: ObjectTable<MAX_OBJECTS>,
    processes: ProcessTable<MAX_PROCESSES, CAPS_PER_PROCESS>,
    endpoints: [Endpoint<ENDPOINT_QUEUE, ENDPOINT_WAITERS>; MAX_ENDPOINTS],
    endpoint_used: u32,
    notifications: [Notification<NOTIFICATION_WAITERS>; MAX_NOTIFICATIONS],
    notification_used: u32,
}

impl KernelState {
    fn new() -> KernelState {
        KernelState {
            objects: ObjectTable::new(),
            processes: ProcessTable::new(),
            endpoints: [(); MAX_ENDPOINTS]
                .map(|_| Endpoint::<ENDPOINT_QUEUE, ENDPOINT_WAITERS>::new()),
            endpoint_used: 0,
            notifications: [(); MAX_NOTIFICATIONS]
                .map(|_| Notification::<NOTIFICATION_WAITERS>::new()),
            notification_used: 0,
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

    fn create_notification(&mut self, process: usize) -> SysResult<Handle> {
        let KernelState {
            objects,
            processes,
            notification_used,
            ..
        } = self;

        let mut index = 0usize;
        while index < MAX_NOTIFICATIONS {
            if *notification_used & (1u32 << index) == 0 {
                break;
            }
            index += 1;
        }
        if index == MAX_NOTIFICATIONS {
            return Err(Error::OutOfMemory);
        }
        *notification_used |= 1u32 << index;

        let caps = match processes.caps_mut(process) {
            Some(caps) => caps,
            None => {
                *notification_used &= !(1u32 << index);
                return Err(Error::NotFound);
            }
        };
        let result = caps.create(
            objects,
            ObjectKind::Notification,
            index,
            NOTIFICATION_CREATOR_RIGHTS,
            Badge::NONE,
        );
        if result.is_err() {
            *notification_used &= !(1u32 << index);
        }
        result
    }

    fn endpoint_send(&mut self, process: usize, handle: Handle, message: Message) -> SysResult<()> {
        let KernelState {
            objects,
            processes,
            endpoints,
            ..
        } = self;
        let capability = processes
            .caps(process)
            .ok_or(Error::NotFound)?
            .lookup(handle, Rights::SEND)?;
        let info = objects.lookup(capability.object())?;
        if info.kind() != ObjectKind::Endpoint {
            return Err(Error::InvalidHandle);
        }
        let index = info.object();
        if index >= MAX_ENDPOINTS {
            return Err(Error::Internal);
        }
        endpoints[index].try_send(message, capability.badge())
    }

    fn endpoint_recv(&mut self, process: usize, handle: Handle) -> SysResult<ReceivedMessage> {
        let KernelState {
            objects,
            processes,
            endpoints,
            ..
        } = self;
        let capability = processes
            .caps(process)
            .ok_or(Error::NotFound)?
            .lookup(handle, Rights::RECV)?;
        let info = objects.lookup(capability.object())?;
        if info.kind() != ObjectKind::Endpoint {
            return Err(Error::InvalidHandle);
        }
        let index = info.object();
        if index >= MAX_ENDPOINTS {
            return Err(Error::Internal);
        }
        endpoints[index].try_recv().ok_or(Error::WouldBlock)
    }

    fn notification_signal(&mut self, process: usize, handle: Handle, mask: u32) -> SysResult<u32> {
        let KernelState {
            objects,
            processes,
            notifications,
            ..
        } = self;
        let capability = processes
            .caps(process)
            .ok_or(Error::NotFound)?
            .lookup(handle, Rights::SIGNAL)?;
        let info = objects.lookup(capability.object())?;
        if info.kind() != ObjectKind::Notification {
            return Err(Error::InvalidHandle);
        }
        let index = info.object();
        if index >= MAX_NOTIFICATIONS {
            return Err(Error::Internal);
        }
        Ok(notifications[index].signal_bits(mask))
    }

    fn notification_take(&mut self, process: usize, handle: Handle, mask: u32) -> SysResult<u32> {
        let KernelState {
            objects,
            processes,
            notifications,
            ..
        } = self;
        let capability = processes
            .caps(process)
            .ok_or(Error::NotFound)?
            .lookup(handle, Rights::WAIT)?;
        let info = objects.lookup(capability.object())?;
        if info.kind() != ObjectKind::Notification {
            return Err(Error::InvalidHandle);
        }
        let index = info.object();
        if index >= MAX_NOTIFICATIONS {
            return Err(Error::Internal);
        }
        notifications[index].take(mask)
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
            notifications,
            notification_used,
            ..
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

        if matches!(objects.lookup(object_id), Err(Error::StaleHandle)) {
            match kind {
                ObjectKind::Endpoint if payload < MAX_ENDPOINTS => {
                    endpoints[payload] = Endpoint::<ENDPOINT_QUEUE, ENDPOINT_WAITERS>::new();
                    *endpoint_used &= !(1u32 << payload);
                }
                ObjectKind::Notification if payload < MAX_NOTIFICATIONS => {
                    notifications[payload] = Notification::<NOTIFICATION_WAITERS>::new();
                    *notification_used &= !(1u32 << payload);
                }
                _ => {}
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

pub fn create_notification(process: usize) -> SysResult<Handle> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .create_notification(process)
}

pub fn endpoint_send(process: usize, handle: Handle, message: Message) -> SysResult<()> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .endpoint_send(process, handle, message)
}

pub fn endpoint_recv(process: usize, handle: Handle) -> SysResult<ReceivedMessage> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .endpoint_recv(process, handle)
}

pub fn notification_signal(process: usize, handle: Handle, mask: u32) -> SysResult<u32> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .notification_signal(process, handle, mask)
}

pub fn notification_take(process: usize, handle: Handle, mask: u32) -> SysResult<u32> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .notification_take(process, handle, mask)
}
