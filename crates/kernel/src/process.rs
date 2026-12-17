//! Kernel process table, capability spaces, and M3.2 IPC object state.
//!
//! This module is the first kernel-side wiring of the host-tested capability
//! and object models. It is intentionally fixed-capacity: processes, global
//! objects, capabilities per process, and endpoint objects are bounded pools.
//! Capacity policy can become dynamic once a slab allocator exists.

use funos_abi::{Badge, Error, Handle, Message, Rights, SysResult};
use funos_kernel_core::ipc::{Endpoint, Notification, ReceivedMessage};
use funos_kernel_core::object::{ObjectId, ObjectKind, ObjectTable};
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
const PROCESS_CREATOR_RIGHTS: Rights = Rights::WAIT.union(Rights::DUPLICATE).union(Rights::MANAGE);

struct KernelState {
    objects: ObjectTable<MAX_OBJECTS>,
    processes: ProcessTable<MAX_PROCESSES, CAPS_PER_PROCESS>,
    endpoints: [Endpoint<ENDPOINT_QUEUE, ENDPOINT_WAITERS>; MAX_ENDPOINTS],
    endpoint_used: u32,
    notifications: [Notification<NOTIFICATION_WAITERS>; MAX_NOTIFICATIONS],
    notification_used: u32,
    process_objects: [Option<ObjectId>; MAX_PROCESSES],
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
            process_objects: [None; MAX_PROCESSES],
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

    fn wait_child(&mut self, parent: usize, handle: Handle) -> SysResult<u32> {
        let KernelState {
            objects, processes, ..
        } = self;
        let caps = processes.caps(parent).ok_or(Error::NotFound)?;
        let capability = caps.lookup(handle, Rights::WAIT)?;
        let info = objects.lookup(capability.object())?;
        if info.kind() != ObjectKind::Process {
            return Err(Error::InvalidHandle);
        }
        let child = info.object();
        if child >= MAX_PROCESSES {
            return Err(Error::Internal);
        }
        let code = processes.exit_code(child).ok_or(Error::WouldBlock)?;
        if code > 0x7fff_ffff {
            return Err(Error::Overflow);
        }
        Ok(code)
    }

    fn install_initial_caps(
        &mut self,
        parent: usize,
        child: usize,
        handles: [Option<Handle>; 2],
    ) -> SysResult<()> {
        if handles.iter().all(|handle| handle.is_none()) {
            return Ok(());
        }
        if handles[0].is_none() || handles[1].is_none() {
            return Err(Error::InvalidArgument);
        }
        let first_handle = handles[0].ok_or(Error::InvalidArgument)?;
        let second_handle = handles[1].ok_or(Error::InvalidArgument)?;
        let KernelState {
            objects, processes, ..
        } = self;
        let (first, second) = {
            let parent_caps = processes.caps(parent).ok_or(Error::NotFound)?;
            let first = parent_caps.lookup(first_handle, Rights::DUPLICATE)?;
            let second = parent_caps.lookup(second_handle, Rights::DUPLICATE)?;
            (first, second)
        };
        let child_caps = processes.caps_mut(child).ok_or(Error::NotFound)?;
        for capability in [first, second] {
            // The shell delegates the same console endpoints to its own
            // children, so duplication remains allowed. Management and
            // transfer rights are not part of the bootstrap capability.
            let rights = capability
                .rights()
                .without(Rights::MANAGE)
                .without(Rights::TRANSFER);
            child_caps.install(objects, capability.object(), rights, capability.badge())?;
        }
        Ok(())
    }

    fn attach_process_object(&mut self, parent: usize, child: usize) -> SysResult<Handle> {
        if child >= MAX_PROCESSES || self.process_objects[child].is_some() {
            return Err(Error::AlreadyExists);
        }
        let KernelState {
            objects,
            processes,
            process_objects,
            ..
        } = self;
        let caps = processes.caps_mut(parent).ok_or(Error::NotFound)?;
        let handle = caps.create(
            objects,
            ObjectKind::Process,
            child,
            PROCESS_CREATOR_RIGHTS,
            Badge::NONE,
        )?;
        let id = caps.lookup(handle, Rights::EMPTY)?.object();
        *process_objects.get_mut(child).ok_or(Error::Internal)? = Some(id);
        Ok(handle)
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
            process_objects,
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
                ObjectKind::Process if payload < MAX_PROCESSES => {
                    let exited = processes.exit_code(payload).is_some();
                    process_objects[payload] = None;
                    if exited {
                        processes.destroy(payload, objects);
                    }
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
        Some(state) => {
            let destroyed = state.processes.destroy(process, &mut state.objects);
            if let Some(object) = state.process_objects.get_mut(process) {
                *object = None;
            }
            destroyed
        }
        None => false,
    }
}

pub fn attach_process_object(parent: usize, child: usize) -> SysResult<Handle> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .attach_process_object(parent, child)
}

pub fn wait_child(parent: usize, handle: Handle) -> SysResult<u32> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .wait_child(parent, handle)
}

pub fn mark_exited(process: usize, code: u32) -> bool {
    let mut kernel = KERNEL.lock();
    let state = match kernel.as_mut() {
        Some(state) => state,
        None => return false,
    };
    if !state.processes.mark_exited(process, code) {
        return false;
    }
    let object = state.process_objects.get(process).copied().flatten();
    let object_alive = object
        .map(|id| state.objects.lookup(id).is_ok())
        .unwrap_or(false);
    if !object_alive {
        if let Some(slot) = state.process_objects.get_mut(process) {
            *slot = None;
        }
        state.processes.destroy(process, &mut state.objects);
    }
    true
}

/// Load a named initrd image into a fresh private address space and return its
/// root and entry. The caller owns the address space until it either switches
/// to it (exec) or creates a process/thread for it (spawn).
pub fn load_named_image(name: &[u8]) -> SysResult<(usize, u64)> {
    let image = crate::initrd::find(name).ok_or(Error::NotFound)?;
    crate::arch::load_user_image(image).ok_or(Error::InvalidArgument)
}

/// Spawn a static ELF from the initrd as a child of `parent`. The returned
/// handle names a `Process` object with WAIT/DUPLICATE/MANAGE rights.
pub fn spawn_child(
    parent: usize,
    name: &[u8],
    cap0: Option<Handle>,
    cap1: Option<Handle>,
) -> SysResult<Handle> {
    let (address_space, entry) = load_named_image(name)?;
    let child = match create_process() {
        Some(child) => child,
        None => {
            crate::arch::destroy_user_address_space(address_space);
            return Err(Error::OutOfMemory);
        }
    };
    {
        let mut kernel = KERNEL.lock();
        let state = kernel.as_mut().ok_or(Error::Internal)?;
        if let Err(error) = state.install_initial_caps(parent, child, [cap0, cap1]) {
            drop(kernel);
            destroy_process(child);
            crate::arch::destroy_user_address_space(address_space);
            return Err(error);
        }
    }
    let handle = match attach_process_object(parent, child) {
        Ok(handle) => handle,
        Err(error) => {
            destroy_process(child);
            crate::arch::destroy_user_address_space(address_space);
            return Err(error);
        }
    };
    let thread = crate::sched::create_user_thread_for_process(
        1,
        child,
        address_space,
        entry,
        funos_abi::USER_STACK_TOP_64,
    );
    if thread.is_none() {
        let _ = revoke_cap(parent, handle);
        destroy_process(child);
        crate::arch::destroy_user_address_space(address_space);
        return Err(Error::OutOfMemory);
    }
    Ok(handle)
}

pub fn is_active(process: usize) -> bool {
    let kernel = KERNEL.lock();
    kernel
        .as_ref()
        .map(|state| state.processes.active(process))
        .unwrap_or(false)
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
