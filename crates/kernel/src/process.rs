//! Kernel process table, capability spaces, and M3.2 IPC object state.
//!
//! This module is the first kernel-side wiring of the host-tested capability
//! and object models. It is intentionally fixed-capacity: processes, global
//! objects, capabilities per process, and endpoint objects are bounded pools.
//! Capacity policy can become dynamic once a slab allocator exists.

#[cfg(feature = "smp-ipc-smoke")]
use core::sync::atomic::{AtomicUsize, Ordering};
use funos_abi::{Badge, Error, Handle, Message, Rights, SysResult};
use funos_kernel_core::ipc::{Endpoint, Notification, ReceivedMessage, SharedMemory};
use funos_kernel_core::object::{ObjectId, ObjectKind, ObjectTable};
use funos_kernel_core::process::ProcessTable;
use funos_kernel_core::wait::WaitQueue;

use crate::sync::IrqLock;

const MAX_OBJECTS: usize = 64;
const MAX_PROCESSES: usize = 16;
const CAPS_PER_PROCESS: usize = 32;
const MAX_ENDPOINTS: usize = 16;
const ENDPOINT_QUEUE: usize = 8;
const ENDPOINT_WAITERS: usize = 8;
const MAX_NOTIFICATIONS: usize = 16;
#[cfg(feature = "smp-ipc-smoke")]
static LAST_NOTIFICATION: AtomicUsize = AtomicUsize::new(usize::MAX);
const NOTIFICATION_WAITERS: usize = 8;
const MAX_SHARED_MEMORY: usize = 8;
const MAX_SHARED_PAGES: usize = funos_abi::USER_SHARED_PAGES_MAX as usize;

/// Result of a syscall that may either complete or block the current thread.
/// A blocked API registers the current thread on the object's wait queue and
/// returns to user with `WouldBlock` after a wake, so callers retry.
pub enum Blockable<T> {
    Ready(T),
    Blocked,
}

const ENDPOINT_CREATOR_RIGHTS: Rights = Rights::SEND
    .union(Rights::RECV)
    .union(Rights::DUPLICATE)
    .union(Rights::MANAGE);
const NOTIFICATION_CREATOR_RIGHTS: Rights = Rights::WAIT
    .union(Rights::SIGNAL)
    .union(Rights::DUPLICATE)
    .union(Rights::MANAGE);
const PROCESS_CREATOR_RIGHTS: Rights = Rights::WAIT.union(Rights::DUPLICATE).union(Rights::MANAGE);
const SHARED_MEMORY_RIGHTS: Rights = Rights::MAP
    .union(Rights::READ)
    .union(Rights::WRITE)
    .union(Rights::DUPLICATE)
    .union(Rights::MANAGE);

fn shared_base() -> u64 {
    #[cfg(target_arch = "x86")]
    {
        funos_abi::USER_SHARED_BASE_32
    }
    #[cfg(not(target_arch = "x86"))]
    {
        funos_abi::USER_SHARED_BASE_64
    }
}

fn release_shared_record(record: &mut SharedMemoryRecord) {
    if !record.in_use {
        return;
    }
    let pages = record.memory.pages();
    let mut index = 0usize;
    while index < pages && index < MAX_SHARED_PAGES {
        if record.frames[index] != 0 {
            crate::memory::free_zeroed_pages(record.frames[index], 1);
            record.frames[index] = 0;
        }
        index += 1;
    }
    record.memory = SharedMemory::empty();
    record.released = false;
    record.in_use = false;
}

fn maybe_release_shared_record(record: &mut SharedMemoryRecord) {
    if record.in_use && record.released && record.memory.mappings() == 0 {
        release_shared_record(record);
    }
}

struct SharedMemoryRecord {
    memory: SharedMemory,
    frames: [u64; MAX_SHARED_PAGES],
    released: bool,
    in_use: bool,
}

impl SharedMemoryRecord {
    const fn new() -> SharedMemoryRecord {
        SharedMemoryRecord {
            memory: SharedMemory::empty(),
            frames: [0; MAX_SHARED_PAGES],
            released: false,
            in_use: false,
        }
    }
}

struct KernelState {
    objects: ObjectTable<MAX_OBJECTS>,
    processes: ProcessTable<MAX_PROCESSES, CAPS_PER_PROCESS>,
    endpoints: [Endpoint<ENDPOINT_QUEUE, ENDPOINT_WAITERS>; MAX_ENDPOINTS],
    endpoint_used: u32,
    notifications: [Notification<NOTIFICATION_WAITERS>; MAX_NOTIFICATIONS],
    notification_used: u32,
    process_objects: [Option<ObjectId>; MAX_PROCESSES],
    process_waiters: WaitQueue<MAX_PROCESSES>,
    shared_memory: [SharedMemoryRecord; MAX_SHARED_MEMORY],
    process_shared: [Option<usize>; MAX_PROCESSES],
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
            process_waiters: WaitQueue::new(),
            shared_memory: [(); MAX_SHARED_MEMORY].map(|_| SharedMemoryRecord::new()),
            process_shared: [None; MAX_PROCESSES],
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
        } else {
            #[cfg(feature = "smp-ipc-smoke")]
            LAST_NOTIFICATION.store(index, Ordering::Release);
        }
        result
    }

    fn endpoint_send(&mut self, process: usize, handle: Handle, message: Message) -> SysResult<()> {
        match self.endpoint_send_blockable(process, handle, message, false)? {
            Blockable::Ready(()) => Ok(()),
            Blockable::Blocked => Err(Error::WouldBlock),
        }
    }

    fn endpoint_send_blockable(
        &mut self,
        process: usize,
        handle: Handle,
        message: Message,
        block: bool,
    ) -> SysResult<Blockable<()>> {
        let (index, badge) = {
            let KernelState {
                objects, processes, ..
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
            (index, capability.badge())
        };
        match self.endpoints[index].try_send(message, badge) {
            Ok(()) => {
                while let Some(waiter) = self.endpoints[index].pop_receiver_waiter() {
                    if crate::sched::wake_thread(waiter) {
                        break;
                    }
                }
                Ok(Blockable::Ready(()))
            }
            Err(Error::WouldBlock) => {
                if !block {
                    return Err(Error::WouldBlock);
                }
                let current = crate::sched::current_thread().ok_or(Error::Internal)?;
                if !self.endpoints[index].register_sender(current) {
                    return Err(Error::Busy);
                }
                Ok(Blockable::Blocked)
            }
            Err(error) => Err(error),
        }
    }

    fn endpoint_recv(&mut self, process: usize, handle: Handle) -> SysResult<ReceivedMessage> {
        match self.endpoint_recv_blockable(process, handle, false)? {
            Blockable::Ready(message) => Ok(message),
            Blockable::Blocked => Err(Error::WouldBlock),
        }
    }

    fn endpoint_recv_blockable(
        &mut self,
        process: usize,
        handle: Handle,
        block: bool,
    ) -> SysResult<Blockable<ReceivedMessage>> {
        let index = {
            let KernelState {
                objects, processes, ..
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
            index
        };
        match self.endpoints[index].try_recv() {
            Some(message) => {
                while let Some(waiter) = self.endpoints[index].pop_sender_waiter() {
                    if crate::sched::wake_thread(waiter) {
                        break;
                    }
                }
                Ok(Blockable::Ready(message))
            }
            None => {
                if !block {
                    return Err(Error::WouldBlock);
                }
                let current = crate::sched::current_thread().ok_or(Error::Internal)?;
                if !self.endpoints[index].register_receiver(current) {
                    return Err(Error::Busy);
                }
                Ok(Blockable::Blocked)
            }
        }
    }

    fn notification_signal(&mut self, process: usize, handle: Handle, mask: u32) -> SysResult<u32> {
        let index = {
            let KernelState {
                objects, processes, ..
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
            index
        };
        let word = self.notifications[index].signal_bits(mask);
        if mask != 0 {
            while let Some(waiter) = self.notifications[index].pop_waiter() {
                let _ = crate::sched::wake_thread(waiter);
            }
        }
        Ok(word)
    }

    fn notification_take(&mut self, process: usize, handle: Handle, mask: u32) -> SysResult<u32> {
        match self.notification_take_blockable(process, handle, mask, false)? {
            Blockable::Ready(bits) => Ok(bits),
            Blockable::Blocked => Err(Error::WouldBlock),
        }
    }

    fn notification_take_blockable(
        &mut self,
        process: usize,
        handle: Handle,
        mask: u32,
        block: bool,
    ) -> SysResult<Blockable<u32>> {
        let index = {
            let KernelState {
                objects, processes, ..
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
            index
        };
        match self.notifications[index].take(mask) {
            Ok(bits) => Ok(Blockable::Ready(bits)),
            Err(Error::WouldBlock) => {
                if !block {
                    return Err(Error::WouldBlock);
                }
                let current = crate::sched::current_thread().ok_or(Error::Internal)?;
                if !self.notifications[index].register_waiter(current) {
                    return Err(Error::Busy);
                }
                Ok(Blockable::Blocked)
            }
            Err(error) => Err(error),
        }
    }

    fn wait_child(&mut self, parent: usize, handle: Handle) -> SysResult<u32> {
        match self.wait_child_blockable(parent, handle, false)? {
            Blockable::Ready(code) => Ok(code),
            Blockable::Blocked => Err(Error::WouldBlock),
        }
    }

    fn wait_child_blockable(
        &mut self,
        parent: usize,
        handle: Handle,
        block: bool,
    ) -> SysResult<Blockable<u32>> {
        let (child, code) = {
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
            if !processes.active(child) {
                return Err(Error::NotFound);
            }
            (child, processes.exit_code(child))
        };
        let code = match code {
            Some(code) => code,
            None => {
                if !block {
                    return Err(Error::WouldBlock);
                }
                let current = crate::sched::current_thread().ok_or(Error::Internal)?;
                if !self.process_waiters.push(current) {
                    return Err(Error::Busy);
                }
                return Ok(Blockable::Blocked);
            }
        };
        if code > 0x7fff_ffff {
            return Err(Error::Overflow);
        }
        let _ = child;
        Ok(Blockable::Ready(code))
    }

    fn create_shared_memory(&mut self, process: usize, pages: usize) -> SysResult<Handle> {
        if pages == 0 || pages > MAX_SHARED_PAGES {
            return Err(Error::InvalidArgument);
        }
        if self.processes.caps(process).is_none() {
            return Err(Error::NotFound);
        }
        let mut slot = 0usize;
        while slot < MAX_SHARED_MEMORY && self.shared_memory[slot].in_use {
            slot += 1;
        }
        if slot == MAX_SHARED_MEMORY {
            return Err(Error::OutOfMemory);
        }
        let mut frames = [0u64; MAX_SHARED_PAGES];
        let mut allocated = 0usize;
        while allocated < pages {
            match crate::memory::alloc_zeroed_page() {
                Some(frame) => frames[allocated] = frame,
                None => {
                    let mut index = 0usize;
                    while index < allocated {
                        crate::memory::free_zeroed_pages(frames[index], 1);
                        index += 1;
                    }
                    return Err(Error::OutOfMemory);
                }
            }
            allocated += 1;
        }
        let memory = match SharedMemory::new(pages) {
            Ok(memory) => memory,
            Err(error) => {
                let mut index = 0usize;
                while index < allocated {
                    crate::memory::free_zeroed_pages(frames[index], 1);
                    index += 1;
                }
                return Err(error);
            }
        };
        let KernelState {
            objects,
            processes,
            shared_memory,
            ..
        } = self;
        shared_memory[slot] = SharedMemoryRecord {
            memory,
            frames,
            released: false,
            in_use: true,
        };
        let caps = match processes.caps_mut(process) {
            Some(caps) => caps,
            None => {
                release_shared_record(&mut shared_memory[slot]);
                return Err(Error::NotFound);
            }
        };
        let result = caps.create(
            objects,
            ObjectKind::SharedMemory,
            slot,
            SHARED_MEMORY_RIGHTS,
            Badge::NONE,
        );
        if result.is_err() {
            release_shared_record(&mut shared_memory[slot]);
        }
        result
    }

    fn map_shared_memory(&mut self, process: usize, handle: Handle) -> SysResult<u64> {
        let KernelState {
            objects,
            processes,
            shared_memory,
            process_shared,
            ..
        } = self;
        let caps = processes.caps(process).ok_or(Error::NotFound)?;
        let capability = caps.lookup(handle, Rights::MAP)?;
        let info = objects.lookup(capability.object())?;
        if info.kind() != ObjectKind::SharedMemory {
            return Err(Error::InvalidHandle);
        }
        let slot = info.object();
        if slot >= MAX_SHARED_MEMORY {
            return Err(Error::Internal);
        }
        if process_shared.get(process).copied().flatten().is_some() {
            return Err(Error::Busy);
        }
        let record = &mut shared_memory[slot];
        if !record.in_use {
            return Err(Error::NotFound);
        }
        let pages = record.memory.pages();
        let frames = record.frames;
        let writable = capability.rights().contains(Rights::WRITE);
        if !crate::arch::map_user_shared_pages_current(&frames[..pages], writable) {
            return Err(Error::OutOfMemory);
        }
        record.memory.attach()?;
        *process_shared.get_mut(process).ok_or(Error::Internal)? = Some(slot);
        Ok(shared_base())
    }

    fn detach_shared_mapping(&mut self, process: usize) {
        let slot = match self.process_shared.get(process).copied().flatten() {
            Some(slot) => slot,
            None => return,
        };
        if let Some(record) = self.shared_memory.get_mut(slot) {
            if record.in_use {
                let _ = record.memory.detach();
                maybe_release_shared_record(record);
            }
        }
        if let Some(entry) = self.process_shared.get_mut(process) {
            *entry = None;
        }
    }

    fn release_shared_object(&mut self, slot: usize) {
        if let Some(record) = self.shared_memory.get_mut(slot) {
            if record.in_use {
                record.released = true;
                maybe_release_shared_record(record);
            }
        }
    }

    fn release_process_slot(&mut self, process: usize) -> bool {
        self.detach_shared_mapping(process);
        let KernelState {
            processes,
            objects,
            process_objects,
            ..
        } = self;
        let destroyed = processes.destroy(process, objects);
        if let Some(slot) = process_objects.get_mut(process) {
            *slot = None;
        }
        destroyed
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
        if handles[0].is_none() {
            return Err(Error::InvalidArgument);
        }
        let first_handle = handles[0].ok_or(Error::InvalidArgument)?;
        let second_handle = handles[1];
        let KernelState {
            objects, processes, ..
        } = self;
        let (first, second) = {
            let parent_caps = processes.caps(parent).ok_or(Error::NotFound)?;
            let first = parent_caps.lookup(first_handle, Rights::DUPLICATE)?;
            let second = match second_handle {
                Some(handle) => Some(parent_caps.lookup(handle, Rights::DUPLICATE)?),
                None => None,
            };
            (first, second)
        };
        let child_caps = processes.caps_mut(child).ok_or(Error::NotFound)?;
        let mut capabilities = [Some(first), second];
        for capability in capabilities.iter_mut().flatten() {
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
        let (object_id, kind, payload) = {
            let KernelState {
                objects, processes, ..
            } = self;
            let object_id = processes
                .caps(process)
                .ok_or(Error::NotFound)?
                .lookup(handle, Rights::EMPTY)?
                .object();
            let info = objects.lookup(object_id)?;
            (object_id, info.kind(), info.object())
        };
        {
            let KernelState {
                objects, processes, ..
            } = self;
            processes
                .caps_mut(process)
                .ok_or(Error::NotFound)?
                .revoke(objects, handle)?;
        }

        if matches!(self.objects.lookup(object_id), Err(Error::StaleHandle)) {
            match kind {
                ObjectKind::Endpoint if payload < MAX_ENDPOINTS => {
                    self.endpoints[payload] = Endpoint::<ENDPOINT_QUEUE, ENDPOINT_WAITERS>::new();
                    self.endpoint_used &= !(1u32 << payload);
                }
                ObjectKind::Notification if payload < MAX_NOTIFICATIONS => {
                    self.notifications[payload] = Notification::<NOTIFICATION_WAITERS>::new();
                    self.notification_used &= !(1u32 << payload);
                }
                ObjectKind::Process if payload < MAX_PROCESSES => {
                    let exited = self.processes.exit_code(payload).is_some();
                    if let Some(slot) = self.process_objects.get_mut(payload) {
                        *slot = None;
                    }
                    if exited {
                        self.release_process_slot(payload);
                    }
                }
                ObjectKind::SharedMemory if payload < MAX_SHARED_MEMORY => {
                    self.release_shared_object(payload);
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
        Some(state) => state.release_process_slot(process),
        None => false,
    }
}

pub fn create_shared_memory(process: usize, pages: usize) -> SysResult<Handle> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .create_shared_memory(process, pages)
}

pub fn map_shared_memory(process: usize, handle: Handle) -> SysResult<u64> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .map_shared_memory(process, handle)
}

pub fn detach_shared_mapping(process: usize) -> bool {
    let mut kernel = KERNEL.lock();
    let state = match kernel.as_mut() {
        Some(state) => state,
        None => return false,
    };
    state.detach_shared_mapping(process);
    true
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

pub fn wait_child_blockable(
    parent: usize,
    handle: Handle,
    block: bool,
) -> SysResult<Blockable<u32>> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .wait_child_blockable(parent, handle, block)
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
        state.release_process_slot(process);
    }
    while let Some(waiter) = state.process_waiters.pop() {
        let _ = crate::sched::wake_thread(waiter);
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

/// Test-only: signal the last notification created by a test process so a
/// blocked waiter can be woken from another CPU.
#[cfg(feature = "smp-ipc-smoke")]
pub fn signal_last_notification(mask: u32) -> bool {
    let index = LAST_NOTIFICATION.load(Ordering::Acquire);
    if index >= MAX_NOTIFICATIONS {
        return false;
    }
    let mut kernel = KERNEL.lock();
    let state = match kernel.as_mut() {
        Some(state) => state,
        None => return false,
    };
    if state.notification_used & (1u32 << index) == 0 {
        return false;
    }
    let _ = state.notifications[index].signal_bits(mask);
    if mask != 0 {
        while let Some(waiter) = state.notifications[index].pop_waiter() {
            if crate::sched::wake_thread(waiter) {
                break;
            }
        }
    }
    true
}

pub fn endpoint_send(process: usize, handle: Handle, message: Message) -> SysResult<()> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .endpoint_send(process, handle, message)
}

pub fn endpoint_send_blockable(
    process: usize,
    handle: Handle,
    message: Message,
    block: bool,
) -> SysResult<Blockable<()>> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .endpoint_send_blockable(process, handle, message, block)
}

pub fn endpoint_recv(process: usize, handle: Handle) -> SysResult<ReceivedMessage> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .endpoint_recv(process, handle)
}

pub fn endpoint_recv_blockable(
    process: usize,
    handle: Handle,
    block: bool,
) -> SysResult<Blockable<ReceivedMessage>> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .endpoint_recv_blockable(process, handle, block)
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

pub fn notification_take_blockable(
    process: usize,
    handle: Handle,
    mask: u32,
    block: bool,
) -> SysResult<Blockable<u32>> {
    let mut kernel = KERNEL.lock();
    kernel
        .as_mut()
        .ok_or(Error::Internal)?
        .notification_take_blockable(process, handle, mask, block)
}
