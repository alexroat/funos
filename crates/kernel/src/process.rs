//! Kernel process table, capability spaces, and M3.2 IPC object state.
//!
//! This module is the first kernel-side wiring of the host-tested capability
//! and object models. It is intentionally fixed-capacity: processes, global
//! objects, capabilities per process, and endpoint objects are bounded pools.
//!
//! Locking (M3.5i):
//!
//! - `PROCESSES` protects process lifecycle metadata, child wait queues, the
//!   Process object id per process, and the shared-mapping slot per process.
//! - `CAPS[p]` protects one process's capability space.
//! - `OBJECTS` protects the global object table plus endpoint, notification,
//!   and shared-memory payloads.
//!
//! The order is `PROCESSES -> CAPS[p] -> OBJECTS`. Capability and IPC data paths
//! take only `CAPS[p] -> OBJECTS`. No path takes `PROCESSES` or `CAPS` while
//! holding `OBJECTS`. Endpoint and notification wakeups take scheduler locks
//! (`THREADS -> RUNQUEUES`) while holding `CAPS[p] -> OBJECTS`; the scheduler
//! never calls back into process/capability/object locks.

use capax_abi::{
    Badge, BootInfo, DeviceDescription, DeviceInfo, Error, Handle, Message, Rights, SysResult,
    DMA_FLAG_SURFACE, MAX_DEVICES, USER_DMA_PAGES_MAX, USER_SURFACE_PAGES_MAX,
};
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
use capax_abi::{
    USER_DEVICE_BASE_64, USER_DEVICE_PAGES_MAX, USER_DEVICE_STRIDE_PAGES, USER_PAGE_SIZE,
};
#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
use capax_abi::{USER_DMA_BASE_64, USER_SURFACE_BASE_64};
use capax_kernel_core::cap::{CapRef, CapabilitySpace};
use capax_kernel_core::ipc::{CapTransfer, Endpoint, Notification, ReceivedMessage, SharedMemory};
use capax_kernel_core::object::{ObjectId, ObjectInfo, ObjectKind, ObjectTable};
use capax_kernel_core::process::ProcessState;
use capax_kernel_core::wait::WaitQueue;
#[cfg(feature = "smp-ipc-smoke")]
use core::sync::atomic::AtomicUsize;
use core::sync::atomic::{AtomicU32, Ordering};

use crate::sync::IrqLock;

const MAX_OBJECTS: usize = 128;
pub(crate) const MAX_PROCESSES: usize = 16;
const CAPS_PER_PROCESS: usize = 32;
const MAX_ENDPOINTS: usize = 32;
const ENDPOINT_QUEUE: usize = 8;
const ENDPOINT_WAITERS: usize = 8;
const MAX_NOTIFICATIONS: usize = 16;
const NOTIFICATION_WAITERS: usize = 8;
const MAX_SHARED_MEMORY: usize = 8;
const MAX_SHARED_PAGES: usize = capax_abi::USER_SHARED_PAGES_MAX as usize;
const MAX_ANON_PAGES: usize = capax_abi::USER_ANON_PAGES_MAX as usize;
const ANON_BITSET_WORDS: usize = (MAX_ANON_PAGES + 63) / 64;
const MAX_DMA_BUFFERS: usize = 8;
const MAX_PROCESS_WAITERS: usize = MAX_PROCESSES;

#[cfg(feature = "smp-ipc-smoke")]
static LAST_NOTIFICATION: AtomicUsize = AtomicUsize::new(usize::MAX);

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
    .union(Rights::TRANSFER)
    .union(Rights::MANAGE);
const NOTIFICATION_CREATOR_RIGHTS: Rights = Rights::WAIT
    .union(Rights::SIGNAL)
    .union(Rights::DUPLICATE)
    .union(Rights::TRANSFER)
    .union(Rights::MANAGE);
const PROCESS_CREATOR_RIGHTS: Rights = Rights::WAIT
    .union(Rights::SIGNAL)
    .union(Rights::DUPLICATE)
    .union(Rights::TRANSFER)
    .union(Rights::MANAGE);
const SELF_PROCESS_RIGHTS: Rights = Rights::SIGNAL
    .union(Rights::DUPLICATE)
    .union(Rights::TRANSFER);
const SHARED_MEMORY_RIGHTS: Rights = Rights::MAP
    .union(Rights::READ)
    .union(Rights::WRITE)
    .union(Rights::DUPLICATE)
    .union(Rights::TRANSFER)
    .union(Rights::MANAGE);
const DEVICE_DIRECTORY_RIGHTS: Rights = Rights::READ
    .union(Rights::MANAGE)
    .union(Rights::DUPLICATE)
    .union(Rights::TRANSFER);
const DEVICE_CREATOR_RIGHTS: Rights = Rights::MAP
    .union(Rights::READ)
    .union(Rights::WRITE)
    .union(Rights::WAIT)
    .union(Rights::DUPLICATE)
    .union(Rights::TRANSFER)
    .union(Rights::MANAGE);
const DMA_BUFFER_RIGHTS: Rights = Rights::MAP
    .union(Rights::READ)
    .union(Rights::WRITE)
    .union(Rights::DUPLICATE)
    .union(Rights::TRANSFER)
    .union(Rights::MANAGE);

fn shared_base() -> u64 {
    #[cfg(target_arch = "x86")]
    {
        capax_abi::USER_SHARED_BASE_32
    }
    #[cfg(not(target_arch = "x86"))]
    {
        capax_abi::USER_SHARED_BASE_64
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

struct DmaBufferRecord {
    base: u64,
    pages: usize,
    surface: bool,
    mappings: u32,
    released: bool,
    in_use: bool,
}

impl DmaBufferRecord {
    const fn new() -> DmaBufferRecord {
        DmaBufferRecord {
            base: 0,
            pages: 0,
            surface: false,
            mappings: 0,
            released: false,
            in_use: false,
        }
    }
}

fn release_dma_record(record: &mut DmaBufferRecord) {
    if !record.in_use {
        return;
    }
    if record.base != 0 && record.pages != 0 {
        crate::memory::free_zeroed_pages(record.base, record.pages);
    }
    *record = DmaBufferRecord::new();
}

fn maybe_release_dma_record(record: &mut DmaBufferRecord) {
    if record.in_use && record.released && record.mappings == 0 {
        release_dma_record(record);
    }
}

struct ProcessMeta {
    active: bool,
    pid: u32,
    ppid: u32,
    state: ProcessState,
    exit_code: u32,
    process_object: Option<ObjectId>,
    shared: Option<usize>,
    anon_used: [u64; ANON_BITSET_WORDS],
    dma: Option<usize>,
    surface: Option<usize>,
    waiters: WaitQueue<MAX_PROCESS_WAITERS>,
}

impl ProcessMeta {
    const fn new() -> ProcessMeta {
        ProcessMeta {
            active: false,
            pid: 0,
            ppid: 0,
            state: ProcessState::Running,
            exit_code: 0,
            process_object: None,
            shared: None,
            anon_used: [0; ANON_BITSET_WORDS],
            dma: None,
            surface: None,
            waiters: WaitQueue::new(),
        }
    }
}

struct ProcessMetaTable {
    slots: [ProcessMeta; MAX_PROCESSES],
}

impl ProcessMetaTable {
    fn new() -> ProcessMetaTable {
        ProcessMetaTable {
            slots: [(); MAX_PROCESSES].map(|_| ProcessMeta::new()),
        }
    }
}

struct ObjectState {
    objects: ObjectTable<MAX_OBJECTS>,
    endpoints: [Endpoint<ENDPOINT_QUEUE, ENDPOINT_WAITERS>; MAX_ENDPOINTS],
    endpoint_used: u32,
    notifications: [Notification<NOTIFICATION_WAITERS>; MAX_NOTIFICATIONS],
    notification_used: u32,
    shared_memory: [SharedMemoryRecord; MAX_SHARED_MEMORY],
    dma_buffers: [DmaBufferRecord; MAX_DMA_BUFFERS],
    devices: [DeviceInfo; MAX_DEVICES],
    device_count: usize,
    device_claims: u32,
}

impl ObjectState {
    fn new() -> ObjectState {
        ObjectState {
            objects: ObjectTable::new(),
            endpoints: [(); MAX_ENDPOINTS].map(|_| Endpoint::new()),
            endpoint_used: 0,
            notifications: [(); MAX_NOTIFICATIONS].map(|_| Notification::new()),
            notification_used: 0,
            shared_memory: [(); MAX_SHARED_MEMORY].map(|_| SharedMemoryRecord::new()),
            dma_buffers: [(); MAX_DMA_BUFFERS].map(|_| DmaBufferRecord::new()),
            devices: [DeviceInfo::EMPTY; MAX_DEVICES],
            device_count: 0,
            device_claims: 0,
        }
    }

    fn detach_shared_slot(&mut self, slot: usize) {
        if let Some(record) = self.shared_memory.get_mut(slot) {
            if record.in_use {
                let _ = record.memory.detach();
                maybe_release_shared_record(record);
            }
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

    fn detach_dma_slot(&mut self, slot: usize) {
        if let Some(record) = self.dma_buffers.get_mut(slot) {
            if record.in_use && record.mappings > 0 {
                record.mappings -= 1;
                maybe_release_dma_record(record);
            }
        }
    }

    fn release_dma_object(&mut self, slot: usize) {
        if let Some(record) = self.dma_buffers.get_mut(slot) {
            if record.in_use {
                record.released = true;
                maybe_release_dma_record(record);
            }
        }
    }
}

static PROCESSES: IrqLock<Option<ProcessMetaTable>> = IrqLock::new(None);
static NEXT_PID: AtomicU32 = AtomicU32::new(1);
static CAPS: [IrqLock<CapabilitySpace<CAPS_PER_PROCESS>>; MAX_PROCESSES] = [
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
    IrqLock::new(CapabilitySpace::new()),
];
static OBJECTS: IrqLock<Option<ObjectState>> = IrqLock::new(None);

pub fn init(info: &BootInfo) {
    {
        let mut processes = PROCESSES.lock();
        *processes = Some(ProcessMetaTable::new());
    }
    for caps in CAPS.iter() {
        let mut guard = caps.lock();
        *guard = CapabilitySpace::new();
    }
    {
        let mut objects = OBJECTS.lock();
        let mut state = ObjectState::new();
        let mut index = 0usize;
        for device in info.devices() {
            if index >= MAX_DEVICES {
                break;
            }
            state.devices[index] = *device;
            index += 1;
        }
        state.device_count = index;
        *objects = Some(state);
    }
    #[cfg(feature = "smp-ipc-smoke")]
    LAST_NOTIFICATION.store(usize::MAX, Ordering::Release);
}

fn cleanup_object_locked(state: &mut ObjectState, info: ObjectInfo) -> Option<usize> {
    let payload = info.object();
    match info.kind() {
        ObjectKind::Endpoint if payload < MAX_ENDPOINTS => {
            // Object references in a queue belong to this endpoint. Drain them
            // before resetting the payload; a released endpoint may itself have
            // queued transfers, so recurse (depth is bounded by the endpoint
            // object pool). Process handles are not transferable.
            let mut transfers = [None; ENDPOINT_QUEUE];
            let mut count = 0usize;
            while let Some((_, transfer)) = state.endpoints[payload].try_recv_with_transfer() {
                if let Some(transfer) = transfer {
                    if count < ENDPOINT_QUEUE {
                        transfers[count] = Some(transfer);
                        count += 1;
                    }
                }
            }
            state.endpoints[payload] = Endpoint::new();
            state.endpoint_used &= !(1u32 << payload);
            for transfer in transfers.iter().take(count).flatten() {
                let id = ObjectId::from_raw(transfer.object());
                if let Ok(Some(released)) = state.objects.release_report(id) {
                    let _ = cleanup_object_locked(state, released);
                }
            }
            None
        }
        ObjectKind::Notification if payload < MAX_NOTIFICATIONS => {
            state.notifications[payload] = Notification::new();
            state.notification_used &= !(1u32 << payload);
            None
        }
        ObjectKind::SharedMemory if payload < MAX_SHARED_MEMORY => {
            state.release_shared_object(payload);
            None
        }
        ObjectKind::Device if payload < MAX_DEVICES => {
            #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
            crate::device_irq::release(payload);
            state.device_claims &= !(1u32 << payload);
            None
        }
        ObjectKind::DmaBuffer if payload < MAX_DMA_BUFFERS => {
            state.release_dma_object(payload);
            None
        }
        ObjectKind::DeviceDirectory => None,
        ObjectKind::Process if payload < MAX_PROCESSES => Some(payload),
        _ => None,
    }
}

pub fn process_id(process: usize) -> Option<u32> {
    let processes = PROCESSES.lock();
    let table = processes.as_ref()?;
    let meta = table.slots.get(process)?;
    if meta.active {
        Some(meta.pid)
    } else {
        None
    }
}

pub fn current_process_id() -> Option<u32> {
    let process = crate::sched::current_process()?;
    process_id(process)
}

pub fn process_ppid(process: usize) -> Option<u32> {
    let processes = PROCESSES.lock();
    let table = processes.as_ref()?;
    let meta = table.slots.get(process)?;
    if meta.active {
        Some(meta.ppid)
    } else {
        None
    }
}

pub fn current_process_ppid() -> Option<u32> {
    let process = crate::sched::current_process()?;
    process_ppid(process)
}

fn set_process_ppid(process: usize, ppid: u32) {
    let mut processes = PROCESSES.lock();
    if let Some(table) = processes.as_mut() {
        if let Some(meta) = table.slots.get_mut(process) {
            meta.ppid = ppid;
        }
    }
}

/// Resolve a process capability handle to the native process id. The kernel
/// does not attach POSIX semantics to this id; a user-space personality may
/// choose an identity mapping.
pub fn handle_process(process: usize, handle: Handle, rights: Rights) -> SysResult<usize> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, rights)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::Process {
        return Err(Error::InvalidArgument);
    }
    let child = info.object();
    if child >= MAX_PROCESSES {
        return Err(Error::Internal);
    }
    Ok(child)
}

pub fn handle_process_id(process: usize, handle: Handle) -> SysResult<u32> {
    let child = handle_process(process, handle, Rights::EMPTY)?;
    process_id(child).ok_or(Error::NotFound)
}

pub fn create_process() -> Option<usize> {
    let mut processes = PROCESSES.lock();
    let table = processes.as_mut()?;
    let mut index = 0usize;
    while index < MAX_PROCESSES {
        if !table.slots[index].active {
            let meta = &mut table.slots[index];
            meta.active = true;
            meta.ppid = 0;
            meta.pid = NEXT_PID.fetch_add(1, Ordering::Relaxed);
            if meta.pid == 0 {
                meta.pid = NEXT_PID.fetch_add(1, Ordering::Relaxed);
            }
            meta.state = ProcessState::Running;
            meta.exit_code = 0;
            meta.process_object = None;
            meta.shared = None;
            meta.anon_used = [0; ANON_BITSET_WORDS];
            meta.dma = None;
            meta.surface = None;
            meta.waiters = WaitQueue::new();
            CAPS[index].lock().reset_bootstrap_slots();
            crate::upcall::reset(index);
            return Some(index);
        }
        index += 1;
    }
    None
}

pub fn destroy_process(process: usize) -> bool {
    let mut waiters = [None; MAX_PROCESS_WAITERS];
    let mut waiter_count = 0usize;
    let mut pending = [None; CAPS_PER_PROCESS];
    let mut pending_count = 0usize;
    {
        let caps_lock = match CAPS.get(process) {
            Some(caps) => caps,
            None => return false,
        };
        let mut processes = PROCESSES.lock();
        let mut caps = caps_lock.lock();
        let mut objects = OBJECTS.lock();
        let table = match processes.as_mut() {
            Some(table) => table,
            None => return false,
        };
        let state = match objects.as_mut() {
            Some(state) => state,
            None => return false,
        };
        let meta = match table.slots.get_mut(process) {
            Some(meta) => meta,
            None => return false,
        };
        if !meta.active {
            return false;
        }
        meta.active = false;
        meta.state = ProcessState::Running;
        meta.exit_code = 0;
        meta.process_object = None;
        while let Some(id) = meta.waiters.pop() {
            if waiter_count < waiters.len() {
                waiters[waiter_count] = Some(id);
                waiter_count += 1;
            }
        }
        if let Some(slot) = meta.shared.take() {
            state.detach_shared_slot(slot);
        }
        if let Some(slot) = meta.dma.take() {
            state.detach_dma_slot(slot);
        }
        if let Some(slot) = meta.surface.take() {
            state.detach_dma_slot(slot);
        }
        let mut reports = [None; CAPS_PER_PROCESS];
        let count = caps.release_all_report(&mut state.objects, &mut reports);
        for info in reports.iter().take(count).flatten() {
            if let Some(child) = cleanup_object_locked(state, *info) {
                if pending_count < pending.len() {
                    pending[pending_count] = Some(child);
                    pending_count += 1;
                }
            }
        }
    }
    for waiter in waiters.iter().take(waiter_count).flatten() {
        let _ = crate::sched::wake_thread(*waiter);
    }
    for child in pending.iter().take(pending_count).flatten() {
        maybe_release_process(*child);
    }
    crate::upcall::reset(process);
    true
}

fn maybe_release_process(process: usize) -> bool {
    {
        let mut processes = PROCESSES.lock();
        let table = match processes.as_mut() {
            Some(table) => table,
            None => return false,
        };
        let meta = match table.slots.get_mut(process) {
            Some(meta) => meta,
            None => return false,
        };
        if !meta.active {
            return false;
        }
        if let Some(object_id) = meta.process_object {
            let alive = {
                let objects = OBJECTS.lock();
                objects
                    .as_ref()
                    .map(|state| state.objects.lookup(object_id).is_ok())
                    .unwrap_or(false)
            };
            if alive {
                return false;
            }
            meta.process_object = None;
        }
        if meta.state != ProcessState::Exited {
            return false;
        }
    }
    destroy_process(process)
}

pub fn is_active(process: usize) -> bool {
    let processes = PROCESSES.lock();
    processes
        .as_ref()
        .and_then(|table| table.slots.get(process))
        .map(|meta| meta.active)
        .unwrap_or(false)
}

pub fn create_endpoint(process: usize) -> SysResult<Handle> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let mut index = 0usize;
    while index < MAX_ENDPOINTS && state.endpoint_used & (1u32 << index) != 0 {
        index += 1;
    }
    if index == MAX_ENDPOINTS {
        return Err(Error::OutOfMemory);
    }
    state.endpoints[index] = Endpoint::new();
    let result = caps.create(
        &mut state.objects,
        ObjectKind::Endpoint,
        index,
        ENDPOINT_CREATOR_RIGHTS,
        Badge::NONE,
    );
    match result {
        Ok(handle) => {
            state.endpoint_used |= 1u32 << index;
            Ok(handle)
        }
        Err(error) => Err(error),
    }
}

pub fn duplicate_cap(process: usize, handle: Handle, rights: Rights) -> SysResult<Handle> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    caps.duplicate(&mut state.objects, handle, rights)
}

pub fn revoke_cap(process: usize, handle: Handle) -> SysResult<()> {
    let pending_child = {
        let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
        let mut caps = caps_lock.lock();
        let mut objects = OBJECTS.lock();
        let state = objects.as_mut().ok_or(Error::Internal)?;
        let report = caps.revoke_report(&mut state.objects, handle)?;
        report.and_then(|info| cleanup_object_locked(state, info))
    };
    if let Some(child) = pending_child {
        maybe_release_process(child);
    }
    Ok(())
}

pub fn create_notification(process: usize) -> SysResult<Handle> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let mut index = 0usize;
    while index < MAX_NOTIFICATIONS && state.notification_used & (1u32 << index) != 0 {
        index += 1;
    }
    if index == MAX_NOTIFICATIONS {
        return Err(Error::OutOfMemory);
    }
    state.notifications[index] = Notification::new();
    let result = caps.create(
        &mut state.objects,
        ObjectKind::Notification,
        index,
        NOTIFICATION_CREATOR_RIGHTS,
        Badge::NONE,
    );
    match result {
        Ok(handle) => {
            state.notification_used |= 1u32 << index;
            #[cfg(feature = "smp-ipc-smoke")]
            LAST_NOTIFICATION.store(index, Ordering::Release);
            Ok(handle)
        }
        Err(error) => Err(error),
    }
}

#[cfg(feature = "smp-ipc-smoke")]
pub fn signal_last_notification(mask: u32) -> bool {
    let index = LAST_NOTIFICATION.load(Ordering::Acquire);
    if index >= MAX_NOTIFICATIONS {
        return false;
    }
    let mut objects = OBJECTS.lock();
    let state = match objects.as_mut() {
        Some(state) => state,
        None => return false,
    };
    if state.notification_used & (1u32 << index) == 0 {
        return false;
    }
    let _ = state.notifications[index].signal_bits(mask);
    if mask != 0 {
        while let Some(waiter) = state.notifications[index].pop_waiter() {
            let _ = crate::sched::wake_thread(waiter);
        }
    }
    true
}

pub fn endpoint_send(process: usize, handle: Handle, message: Message) -> SysResult<()> {
    match endpoint_send_blockable(process, handle, message, false)? {
        Blockable::Ready(()) => Ok(()),
        Blockable::Blocked => Err(Error::WouldBlock),
    }
}

pub fn endpoint_send_blockable(
    process: usize,
    handle: Handle,
    message: Message,
    block: bool,
) -> SysResult<Blockable<()>> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::SEND)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::Endpoint {
        return Err(Error::InvalidHandle);
    }
    let index = info.object();
    if index >= MAX_ENDPOINTS {
        return Err(Error::Internal);
    }
    match state.endpoints[index].try_send(message, capability.badge()) {
        Ok(()) => {
            while let Some(waiter) = state.endpoints[index].pop_receiver_waiter() {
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
            if !state.endpoints[index].register_sender(current) {
                return Err(Error::Busy);
            }
            Ok(Blockable::Blocked)
        }
        Err(error) => Err(error),
    }
}

pub fn endpoint_send_cap(
    process: usize,
    handle: Handle,
    message: Message,
    cap: Handle,
) -> SysResult<()> {
    match endpoint_send_cap_blockable(process, handle, message, cap, false)? {
        Blockable::Ready(()) => Ok(()),
        Blockable::Blocked => Err(Error::WouldBlock),
    }
}

/// Send a message and transfer `cap` (removing it from the sender). The object
/// reference moves from the sender's capability table to the endpoint queue.
pub fn endpoint_send_cap_blockable(
    process: usize,
    handle: Handle,
    message: Message,
    cap: Handle,
    block: bool,
) -> SysResult<Blockable<()>> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let endpoint_cap = caps.lookup(handle, Rights::SEND)?;
    let endpoint_info = state.objects.lookup(endpoint_cap.object())?;
    if endpoint_info.kind() != ObjectKind::Endpoint {
        return Err(Error::InvalidHandle);
    }
    let index = endpoint_info.object();
    if index >= MAX_ENDPOINTS {
        return Err(Error::Internal);
    }
    let transfer_cap = caps.lookup(cap, Rights::TRANSFER)?;
    if transfer_cap.object() == endpoint_cap.object() {
        return Err(Error::InvalidArgument);
    }
    if !state
        .objects
        .lookup(transfer_cap.object())?
        .kind()
        .is_transferable()
    {
        return Err(Error::NotSupported);
    }
    if state.endpoints[index].is_full() {
        if !block {
            return Err(Error::WouldBlock);
        }
        let current = crate::sched::current_thread().ok_or(Error::Internal)?;
        if !state.endpoints[index].register_sender(current) {
            return Err(Error::Busy);
        }
        return Ok(Blockable::Blocked);
    }
    let taken = caps.take(cap, Rights::TRANSFER)?;
    let transfer = CapTransfer::new(
        taken.object().raw(),
        taken.rights().bits(),
        taken.badge().value(),
    );
    if let Err(error) =
        state.endpoints[index].try_send_with_transfer(message, endpoint_cap.badge(), Some(transfer))
    {
        // Capacity was checked under the same object lock, so this is
        // unreachable; release the moved reference to avoid a leak if it is
        // ever reached.
        let _ = state.objects.release(taken.object());
        return Err(error);
    }
    while let Some(waiter) = state.endpoints[index].pop_receiver_waiter() {
        if crate::sched::wake_thread(waiter) {
            break;
        }
    }
    Ok(Blockable::Ready(()))
}

pub fn endpoint_recv_cap(
    process: usize,
    handle: Handle,
) -> SysResult<(ReceivedMessage, Option<Handle>)> {
    match endpoint_recv_cap_blockable(process, handle, false)? {
        Blockable::Ready(received) => Ok(received),
        Blockable::Blocked => Err(Error::WouldBlock),
    }
}

/// Receive a message and, if present, install its attached capability in the
/// caller's capability space. A full capability table leaves the message queued
/// so the caller can free a slot and retry.
pub fn endpoint_recv_cap_blockable(
    process: usize,
    handle: Handle,
    block: bool,
) -> SysResult<Blockable<(ReceivedMessage, Option<Handle>)>> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::RECV)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::Endpoint {
        return Err(Error::InvalidHandle);
    }
    let index = info.object();
    if index >= MAX_ENDPOINTS {
        return Err(Error::Internal);
    }
    if let Some((_, transfer)) = state.endpoints[index].peek_with_transfer() {
        let new_handle = if let Some(transfer) = transfer {
            let rights = Rights::from_bits(transfer.rights()).ok_or(Error::Internal)?;
            let id = ObjectId::from_raw(transfer.object());
            let badge = Badge::new(transfer.badge());
            Some(caps.install(&mut state.objects, id, rights, badge)?)
        } else {
            None
        };
        let (dequeued, dequeued_transfer) = match state.endpoints[index].try_recv_with_transfer() {
            Some(pair) => pair,
            None => {
                if let Some(handle) = new_handle {
                    let _ = caps.revoke(&mut state.objects, handle);
                }
                return Err(Error::Internal);
            }
        };
        if let Some(transfer) = dequeued_transfer {
            let id = ObjectId::from_raw(transfer.object());
            let _ = state.objects.release(id);
        }
        while let Some(waiter) = state.endpoints[index].pop_sender_waiter() {
            if crate::sched::wake_thread(waiter) {
                break;
            }
        }
        return Ok(Blockable::Ready((dequeued, new_handle)));
    }
    if !block {
        return Err(Error::WouldBlock);
    }
    let current = crate::sched::current_thread().ok_or(Error::Internal)?;
    if !state.endpoints[index].register_receiver(current) {
        return Err(Error::Busy);
    }
    Ok(Blockable::Blocked)
}

pub fn endpoint_recv(process: usize, handle: Handle) -> SysResult<ReceivedMessage> {
    match endpoint_recv_blockable(process, handle, false)? {
        Blockable::Ready(message) => Ok(message),
        Blockable::Blocked => Err(Error::WouldBlock),
    }
}

pub fn endpoint_recv_blockable(
    process: usize,
    handle: Handle,
    block: bool,
) -> SysResult<Blockable<ReceivedMessage>> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::RECV)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::Endpoint {
        return Err(Error::InvalidHandle);
    }
    let index = info.object();
    if index >= MAX_ENDPOINTS {
        return Err(Error::Internal);
    }
    if state.endpoints[index].head_has_transfer() {
        return Err(Error::NotSupported);
    }
    match state.endpoints[index].try_recv() {
        Some(message) => {
            while let Some(waiter) = state.endpoints[index].pop_sender_waiter() {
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
            if !state.endpoints[index].register_receiver(current) {
                return Err(Error::Busy);
            }
            Ok(Blockable::Blocked)
        }
    }
}

pub fn notification_signal(process: usize, handle: Handle, mask: u32) -> SysResult<u32> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::SIGNAL)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::Notification {
        return Err(Error::InvalidHandle);
    }
    let index = info.object();
    if index >= MAX_NOTIFICATIONS {
        return Err(Error::Internal);
    }
    let word = state.notifications[index].signal_bits(mask);
    if mask != 0 {
        while let Some(waiter) = state.notifications[index].pop_waiter() {
            let _ = crate::sched::wake_thread(waiter);
        }
    }
    Ok(word)
}

pub fn notification_take(process: usize, handle: Handle, mask: u32) -> SysResult<u32> {
    match notification_take_blockable(process, handle, mask, false)? {
        Blockable::Ready(bits) => Ok(bits),
        Blockable::Blocked => Err(Error::WouldBlock),
    }
}

pub fn notification_take_blockable(
    process: usize,
    handle: Handle,
    mask: u32,
    block: bool,
) -> SysResult<Blockable<u32>> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::WAIT)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::Notification {
        return Err(Error::InvalidHandle);
    }
    let index = info.object();
    if index >= MAX_NOTIFICATIONS {
        return Err(Error::Internal);
    }
    match state.notifications[index].take(mask) {
        Ok(bits) => Ok(Blockable::Ready(bits)),
        Err(Error::WouldBlock) => {
            if !block {
                return Err(Error::WouldBlock);
            }
            let current = crate::sched::current_thread().ok_or(Error::Internal)?;
            if !state.notifications[index].register_waiter(current) {
                return Err(Error::Busy);
            }
            Ok(Blockable::Blocked)
        }
        Err(error) => Err(error),
    }
}

pub fn wait_child(parent: usize, handle: Handle) -> SysResult<u32> {
    match wait_child_blockable(parent, handle, false)? {
        Blockable::Ready(code) => Ok(code),
        Blockable::Blocked => Err(Error::WouldBlock),
    }
}

pub fn wait_child_blockable(
    parent: usize,
    handle: Handle,
    block: bool,
) -> SysResult<Blockable<u32>> {
    let mut processes = PROCESSES.lock();
    let table = processes.as_mut().ok_or(Error::Internal)?;
    let parent_active = table
        .slots
        .get(parent)
        .map(|meta| meta.active)
        .unwrap_or(false);
    if !parent_active {
        return Err(Error::NotFound);
    }
    let caps_lock = CAPS.get(parent).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::WAIT)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::Process {
        return Err(Error::InvalidHandle);
    }
    let child = info.object();
    if child >= MAX_PROCESSES {
        return Err(Error::Internal);
    }
    let child_meta = table.slots.get_mut(child).ok_or(Error::NotFound)?;
    if !child_meta.active {
        return Err(Error::NotFound);
    }
    let code = if child_meta.state == ProcessState::Exited {
        Some(child_meta.exit_code)
    } else {
        None
    };
    match code {
        Some(code) => {
            if code > 0x7fff_ffff {
                Err(Error::Overflow)
            } else {
                Ok(Blockable::Ready(code))
            }
        }
        None => {
            if !block {
                return Err(Error::WouldBlock);
            }
            let current = crate::sched::current_thread().ok_or(Error::Internal)?;
            if !child_meta.waiters.push(current) {
                return Err(Error::Busy);
            }
            Ok(Blockable::Blocked)
        }
    }
}

/// Return a capability to the calling process's own process object. This is
/// a generic capability mechanism; no POSIX PID policy is involved.
pub fn self_process_handle(process: usize) -> SysResult<Handle> {
    let mut processes = PROCESSES.lock();
    let table = processes.as_mut().ok_or(Error::Internal)?;
    let meta = table.slots.get_mut(process).ok_or(Error::NotFound)?;
    if !meta.active {
        return Err(Error::NotFound);
    }
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let (id, created) = match meta.process_object {
        Some(id) => (id, false),
        None => {
            let id = state.objects.create(ObjectKind::Process, process)?;
            meta.process_object = Some(id);
            (id, true)
        }
    };
    match caps.install(&mut state.objects, id, SELF_PROCESS_RIGHTS, Badge::NONE) {
        Ok(handle) => Ok(handle),
        Err(error) => {
            if created {
                let _ = state.objects.release(id);
                meta.process_object = None;
            }
            Err(error)
        }
    }
}

pub fn attach_process_object(parent: usize, child: usize) -> SysResult<Handle> {
    let mut processes = PROCESSES.lock();
    let table = processes.as_mut().ok_or(Error::Internal)?;
    let parent_active = table
        .slots
        .get(parent)
        .map(|meta| meta.active)
        .unwrap_or(false);
    if !parent_active {
        return Err(Error::NotFound);
    }
    let child_meta = table.slots.get_mut(child).ok_or(Error::NotFound)?;
    if !child_meta.active {
        return Err(Error::NotFound);
    }
    let caps_lock = CAPS.get(parent).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    if let Some(id) = child_meta.process_object {
        return caps.install(&mut state.objects, id, PROCESS_CREATOR_RIGHTS, Badge::NONE);
    }
    let handle = caps.create(
        &mut state.objects,
        ObjectKind::Process,
        child,
        PROCESS_CREATOR_RIGHTS,
        Badge::NONE,
    )?;
    let id = caps.lookup(handle, Rights::EMPTY)?.object();
    child_meta.process_object = Some(id);
    Ok(handle)
}

fn install_initial_caps(
    parent: usize,
    child: usize,
    handles: [Option<Handle>; 8],
) -> SysResult<()> {
    if handles.iter().all(|handle| handle.is_none()) {
        return Ok(());
    }
    if handles[0].is_none() {
        return Err(Error::InvalidArgument);
    }
    let mut retained: [Option<CapRef>; 8] = [None; 8];
    {
        let caps_lock = CAPS.get(parent).ok_or(Error::NotFound)?;
        let caps = caps_lock.lock();
        let mut objects = OBJECTS.lock();
        let state = objects.as_mut().ok_or(Error::Internal)?;
        let mut index = 0usize;
        while index < handles.len() {
            if let Some(handle) = handles[index] {
                match caps.lookup(handle, Rights::DUPLICATE) {
                    Ok(capability) => match state.objects.retain(capability.object()) {
                        Ok(()) => retained[index] = Some(capability),
                        Err(error) => {
                            let mut release = 0usize;
                            while release < retained.len() {
                                if let Some(capability) = retained[release] {
                                    let _ = state.objects.release(capability.object());
                                }
                                release += 1;
                            }
                            return Err(error);
                        }
                    },
                    Err(error) => {
                        let mut release = 0usize;
                        while release < retained.len() {
                            if let Some(capability) = retained[release] {
                                let _ = state.objects.release(capability.object());
                            }
                            release += 1;
                        }
                        return Err(error);
                    }
                }
            }
            index += 1;
        }
    }
    let caps_lock = CAPS.get(child).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let mut result = Ok(());
    let mut index = 0usize;
    while index < retained.len() {
        if let Some(capability) = retained[index] {
            let rights = capability
                .rights()
                .without(Rights::MANAGE)
                .without(Rights::TRANSFER);
            if let Err(error) = caps.install(
                &mut state.objects,
                capability.object(),
                rights,
                capability.badge(),
            ) {
                result = Err(error);
                break;
            }
        }
        index += 1;
    }
    index = 0usize;
    while index < retained.len() {
        if let Some(capability) = retained[index] {
            let _ = state.objects.release_report(capability.object());
        }
        index += 1;
    }
    result
}

pub fn create_device_directory(process: usize) -> SysResult<Handle> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    caps.create(
        &mut state.objects,
        ObjectKind::DeviceDirectory,
        0,
        DEVICE_DIRECTORY_RIGHTS,
        Badge::NONE,
    )
}

pub fn device_count(process: usize, handle: Handle) -> SysResult<usize> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let objects = OBJECTS.lock();
    let state = objects.as_ref().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::READ)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::DeviceDirectory {
        return Err(Error::InvalidHandle);
    }
    Ok(state.device_count)
}

pub fn device_info(process: usize, handle: Handle) -> SysResult<DeviceDescription> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let objects = OBJECTS.lock();
    let state = objects.as_ref().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::READ)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::Device {
        return Err(Error::InvalidHandle);
    }
    let index = info.object();
    if index >= state.device_count || index >= MAX_DEVICES {
        return Err(Error::InvalidArgument);
    }
    Ok(state.devices[index].description())
}

pub fn device_claim(process: usize, handle: Handle, index: usize) -> SysResult<Handle> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::MANAGE)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::DeviceDirectory {
        return Err(Error::InvalidHandle);
    }
    if index >= state.device_count || index >= MAX_DEVICES {
        return Err(Error::InvalidArgument);
    }
    let bit = 1u32 << index;
    if state.device_claims & bit != 0 {
        return Err(Error::AlreadyExists);
    }
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        if !crate::device_irq::claim(index, state.devices[index].irq) {
            return Err(Error::InvalidArgument);
        }
    }
    state.device_claims |= bit;
    let result = caps.create(
        &mut state.objects,
        ObjectKind::Device,
        index,
        DEVICE_CREATOR_RIGHTS,
        Badge::NONE,
    );
    if result.is_err() {
        state.device_claims &= !bit;
        #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
        crate::device_irq::release(index);
    }
    result
}

pub fn device_map(process: usize, handle: Handle) -> SysResult<u64> {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
        let caps = caps_lock.lock();
        let objects = OBJECTS.lock();
        let state = objects.as_ref().ok_or(Error::Internal)?;
        let capability = caps.lookup(handle, Rights::MAP.union(Rights::READ))?;
        let info = state.objects.lookup(capability.object())?;
        if info.kind() != ObjectKind::Device {
            return Err(Error::InvalidHandle);
        }
        let index = info.object();
        if index >= state.device_count || index >= MAX_DEVICES {
            return Err(Error::InvalidArgument);
        }
        let stride = USER_DEVICE_STRIDE_PAGES as usize;
        if index >= (USER_DEVICE_PAGES_MAX as usize) / stride {
            return Err(Error::NoSlots);
        }
        let device = state.devices[index];
        if device.mmio_len == 0 {
            return Err(Error::InvalidArgument);
        }
        let page = device.mmio_base & !(USER_PAGE_SIZE - 1);
        let pages = ((device.mmio_len + USER_PAGE_SIZE - 1) / USER_PAGE_SIZE) as usize;
        if pages == 0 || pages > stride {
            return Err(Error::InvalidArgument);
        }
        let writable = capability.rights().contains(Rights::WRITE);
        if !crate::arch::map_user_device_pages_current(index, page, pages, writable) {
            return Err(Error::OutOfMemory);
        }
        let offset = device.mmio_base & (USER_PAGE_SIZE - 1);
        Ok(USER_DEVICE_BASE_64 + (index as u64) * (stride as u64) * USER_PAGE_SIZE + offset)
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let _ = (process, handle);
        Err(Error::NotSupported)
    }
}

pub fn device_irq_wait(process: usize, handle: Handle, block: bool) -> SysResult<Blockable<()>> {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
        let caps = caps_lock.lock();
        let objects = OBJECTS.lock();
        let state = objects.as_ref().ok_or(Error::Internal)?;
        let capability = caps.lookup(handle, Rights::WAIT)?;
        let info = state.objects.lookup(capability.object())?;
        if info.kind() != ObjectKind::Device {
            return Err(Error::InvalidHandle);
        }
        let index = info.object();
        if index >= state.device_count || index >= MAX_DEVICES {
            return Err(Error::InvalidArgument);
        }
        let cpu = crate::percpu::current_index().ok_or(Error::Internal)?;
        let waiter = if block {
            Some(crate::sched::current_thread().ok_or(Error::Internal)?)
        } else {
            None
        };
        crate::device_irq::wait(index, cpu, waiter)
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let _ = (process, handle, block);
        Err(Error::NotSupported)
    }
}

pub fn device_irq_ack(process: usize, handle: Handle) -> SysResult<()> {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
        let caps = caps_lock.lock();
        let objects = OBJECTS.lock();
        let state = objects.as_ref().ok_or(Error::Internal)?;
        let capability = caps.lookup(handle, Rights::WAIT)?;
        let info = state.objects.lookup(capability.object())?;
        if info.kind() != ObjectKind::Device {
            return Err(Error::InvalidHandle);
        }
        let index = info.object();
        if index >= state.device_count || index >= MAX_DEVICES {
            return Err(Error::InvalidArgument);
        }
        crate::device_irq::ack(index)
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let _ = (process, handle);
        Err(Error::NotSupported)
    }
}

pub fn create_dma_buffer(process: usize, pages: usize, flags: usize) -> SysResult<Handle> {
    if flags & !(DMA_FLAG_SURFACE as usize) != 0 {
        return Err(Error::InvalidArgument);
    }
    let surface = flags & (DMA_FLAG_SURFACE as usize) != 0;
    let max_pages = if surface {
        USER_SURFACE_PAGES_MAX as usize
    } else {
        USER_DMA_PAGES_MAX as usize
    };
    if pages == 0 || pages > max_pages {
        return Err(Error::InvalidArgument);
    }
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let mut slot = 0usize;
    while slot < MAX_DMA_BUFFERS && state.dma_buffers[slot].in_use {
        slot += 1;
    }
    if slot == MAX_DMA_BUFFERS {
        return Err(Error::OutOfMemory);
    }
    let base = match crate::memory::alloc_zeroed_pages(pages) {
        Some(base) => base,
        None => return Err(Error::OutOfMemory),
    };
    state.dma_buffers[slot] = DmaBufferRecord {
        base,
        pages,
        surface,
        mappings: 0,
        released: false,
        in_use: true,
    };
    let result = caps.create(
        &mut state.objects,
        ObjectKind::DmaBuffer,
        slot,
        DMA_BUFFER_RIGHTS,
        Badge::NONE,
    );
    if result.is_err() {
        release_dma_record(&mut state.dma_buffers[slot]);
    }
    result
}

pub fn dma_physical(process: usize, handle: Handle) -> SysResult<u64> {
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let objects = OBJECTS.lock();
    let state = objects.as_ref().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::MANAGE)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::DmaBuffer {
        return Err(Error::InvalidHandle);
    }
    let slot = info.object();
    if slot >= MAX_DMA_BUFFERS {
        return Err(Error::Internal);
    }
    let record = state.dma_buffers.get(slot).ok_or(Error::NotFound)?;
    if !record.in_use {
        return Err(Error::NotFound);
    }
    Ok(record.base)
}

pub fn map_dma_buffer(process: usize, handle: Handle) -> SysResult<u64> {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        let mut processes = PROCESSES.lock();
        let table = processes.as_mut().ok_or(Error::Internal)?;
        let meta = table.slots.get_mut(process).ok_or(Error::NotFound)?;
        if !meta.active {
            return Err(Error::NotFound);
        }
        let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
        let caps = caps_lock.lock();
        let mut objects = OBJECTS.lock();
        let (slot, base, pages, surface, writable) = {
            let state = objects.as_ref().ok_or(Error::Internal)?;
            let capability = caps.lookup(handle, Rights::MAP.union(Rights::READ))?;
            let info = state.objects.lookup(capability.object())?;
            if info.kind() != ObjectKind::DmaBuffer {
                return Err(Error::InvalidHandle);
            }
            let slot = info.object();
            if slot >= MAX_DMA_BUFFERS {
                return Err(Error::Internal);
            }
            let record = state.dma_buffers.get(slot).ok_or(Error::NotFound)?;
            if !record.in_use {
                return Err(Error::NotFound);
            }
            (
                slot,
                record.base,
                record.pages,
                record.surface,
                capability.rights().contains(Rights::WRITE),
            )
        };
        if surface {
            if meta.surface.is_some() {
                return Err(Error::Busy);
            }
        } else if meta.dma.is_some() {
            return Err(Error::Busy);
        }
        if !crate::arch::map_user_buffer_pages_current(base, pages, surface, writable) {
            return Err(Error::OutOfMemory);
        }
        let state = objects.as_mut().ok_or(Error::Internal)?;
        let record = state.dma_buffers.get_mut(slot).ok_or(Error::NotFound)?;
        record.mappings = record.mappings.checked_add(1).ok_or(Error::Overflow)?;
        if surface {
            meta.surface = Some(slot);
            Ok(USER_SURFACE_BASE_64)
        } else {
            meta.dma = Some(slot);
            Ok(USER_DMA_BASE_64)
        }
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let _ = (process, handle);
        Err(Error::NotSupported)
    }
}

pub fn create_shared_memory(process: usize, pages: usize) -> SysResult<Handle> {
    if pages == 0 || pages > MAX_SHARED_PAGES {
        return Err(Error::InvalidArgument);
    }
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let mut slot = 0usize;
    while slot < MAX_SHARED_MEMORY && state.shared_memory[slot].in_use {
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
    state.shared_memory[slot] = SharedMemoryRecord {
        memory,
        frames,
        released: false,
        in_use: true,
    };
    let result = caps.create(
        &mut state.objects,
        ObjectKind::SharedMemory,
        slot,
        SHARED_MEMORY_RIGHTS,
        Badge::NONE,
    );
    if result.is_err() {
        release_shared_record(&mut state.shared_memory[slot]);
    }
    result
}

fn anon_used(bits: &[u64; ANON_BITSET_WORDS], page: usize) -> bool {
    (bits[page / 64] & (1u64 << (page % 64))) != 0
}

fn anon_set(bits: &mut [u64; ANON_BITSET_WORDS], page: usize, used: bool) {
    let mask = 1u64 << (page % 64);
    if used {
        bits[page / 64] |= mask;
    } else {
        bits[page / 64] &= !mask;
    }
}

fn anon_find_run(bits: &[u64; ANON_BITSET_WORDS], pages: usize) -> Option<usize> {
    let mut run = 0usize;
    let mut page = 0usize;
    while page < MAX_ANON_PAGES {
        if anon_used(bits, page) {
            run = 0;
        } else {
            run += 1;
            if run == pages {
                return Some(page + 1 - pages);
            }
        }
        page += 1;
    }
    None
}

pub fn map_anonymous_pages(process: usize, pages: usize) -> SysResult<u64> {
    if pages == 0 || pages > MAX_ANON_PAGES {
        return Err(Error::InvalidArgument);
    }
    let mut frames = [0u64; MAX_ANON_PAGES];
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
    let mut processes = PROCESSES.lock();
    let table = match processes.as_mut() {
        Some(table) => table,
        None => {
            let mut index = 0usize;
            while index < allocated {
                crate::memory::free_zeroed_pages(frames[index], 1);
                index += 1;
            }
            return Err(Error::Internal);
        }
    };
    let meta = match table.slots.get_mut(process) {
        Some(meta) => meta,
        None => {
            let mut index = 0usize;
            while index < allocated {
                crate::memory::free_zeroed_pages(frames[index], 1);
                index += 1;
            }
            return Err(Error::NotFound);
        }
    };
    if !meta.active {
        let mut index = 0usize;
        while index < allocated {
            crate::memory::free_zeroed_pages(frames[index], 1);
            index += 1;
        }
        return Err(Error::NotFound);
    }
    let first_page = match anon_find_run(&meta.anon_used, pages) {
        Some(page) => page,
        None => {
            let mut index = 0usize;
            while index < allocated {
                crate::memory::free_zeroed_pages(frames[index], 1);
                index += 1;
            }
            return Err(Error::OutOfMemory);
        }
    };
    let base = capax_abi::USER_ANON_BASE_64 + (first_page as u64) * capax_abi::USER_PAGE_SIZE;
    if !crate::arch::map_user_anon_pages_current(&frames[..pages], base, true) {
        let mut index = 0usize;
        while index < allocated {
            crate::memory::free_zeroed_pages(frames[index], 1);
            index += 1;
        }
        return Err(Error::OutOfMemory);
    }
    let mut page = first_page;
    while page < first_page + pages {
        anon_set(&mut meta.anon_used, page, true);
        page += 1;
    }
    Ok(base)
}

pub fn unmap_anonymous_pages(process: usize, address: u64, pages: usize) -> SysResult<()> {
    if pages == 0 || pages > MAX_ANON_PAGES {
        return Err(Error::InvalidArgument);
    }
    if address < capax_abi::USER_ANON_BASE_64 || address % capax_abi::USER_PAGE_SIZE != 0 {
        return Err(Error::InvalidArgument);
    }
    let start = ((address - capax_abi::USER_ANON_BASE_64) / capax_abi::USER_PAGE_SIZE) as usize;
    if start + pages > MAX_ANON_PAGES {
        return Err(Error::InvalidArgument);
    }
    let mut processes = PROCESSES.lock();
    let table = match processes.as_mut() {
        Some(table) => table,
        None => return Err(Error::Internal),
    };
    let meta = match table.slots.get_mut(process) {
        Some(meta) => meta,
        None => return Err(Error::NotFound),
    };
    if !meta.active {
        return Err(Error::NotFound);
    }
    let mut page = start;
    while page < start + pages {
        if !anon_used(&meta.anon_used, page) {
            return Err(Error::InvalidArgument);
        }
        page += 1;
    }
    if !crate::arch::unmap_user_anon_pages_current(address, pages) {
        return Err(Error::Internal);
    }
    let mut page = start;
    while page < start + pages {
        anon_set(&mut meta.anon_used, page, false);
        page += 1;
    }
    Ok(())
}

pub fn protect_anonymous_pages(
    process: usize,
    address: u64,
    pages: usize,
    writable: bool,
) -> SysResult<()> {
    if pages == 0 || pages > MAX_ANON_PAGES {
        return Err(Error::InvalidArgument);
    }
    if address < capax_abi::USER_ANON_BASE_64 || address % capax_abi::USER_PAGE_SIZE != 0 {
        return Err(Error::InvalidArgument);
    }
    let start = ((address - capax_abi::USER_ANON_BASE_64) / capax_abi::USER_PAGE_SIZE) as usize;
    if start + pages > MAX_ANON_PAGES {
        return Err(Error::InvalidArgument);
    }
    let mut processes = PROCESSES.lock();
    let table = match processes.as_mut() {
        Some(table) => table,
        None => return Err(Error::Internal),
    };
    let meta = match table.slots.get_mut(process) {
        Some(meta) => meta,
        None => return Err(Error::NotFound),
    };
    if !meta.active {
        return Err(Error::NotFound);
    }
    let mut page = start;
    while page < start + pages {
        if !anon_used(&meta.anon_used, page) {
            return Err(Error::InvalidArgument);
        }
        page += 1;
    }
    if !crate::arch::protect_user_anon_pages_current(address, pages, writable) {
        return Err(Error::Internal);
    }
    Ok(())
}

pub fn inherit_anonymous_pages(parent: usize, child: usize) {
    let mut processes = PROCESSES.lock();
    if let Some(table) = processes.as_mut() {
        let parent_bits = match table.slots.get(parent) {
            Some(meta) if meta.active => Some(meta.anon_used),
            _ => None,
        };
        if let Some(bits) = parent_bits {
            if let Some(child_meta) = table.slots.get_mut(child) {
                if child_meta.active {
                    child_meta.anon_used = bits;
                }
            }
        }
    }
}

pub fn reset_anonymous_pages(process: usize) {
    let mut processes = PROCESSES.lock();
    if let Some(table) = processes.as_mut() {
        if let Some(meta) = table.slots.get_mut(process) {
            meta.anon_used = [0; ANON_BITSET_WORDS];
        }
    }
}

pub fn map_shared_memory(process: usize, handle: Handle) -> SysResult<u64> {
    let mut processes = PROCESSES.lock();
    let table = processes.as_mut().ok_or(Error::Internal)?;
    let meta = table.slots.get_mut(process).ok_or(Error::NotFound)?;
    if !meta.active {
        return Err(Error::NotFound);
    }
    if meta.shared.is_some() {
        return Err(Error::Busy);
    }
    let caps_lock = CAPS.get(process).ok_or(Error::NotFound)?;
    let caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    let capability = caps.lookup(handle, Rights::MAP)?;
    let info = state.objects.lookup(capability.object())?;
    if info.kind() != ObjectKind::SharedMemory {
        return Err(Error::InvalidHandle);
    }
    let slot = info.object();
    if slot >= MAX_SHARED_MEMORY {
        return Err(Error::Internal);
    }
    let record = &mut state.shared_memory[slot];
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
    meta.shared = Some(slot);
    Ok(shared_base())
}

pub fn detach_mapped_buffers(process: usize) -> bool {
    let (shared, dma, surface) = {
        let mut processes = PROCESSES.lock();
        let table = match processes.as_mut() {
            Some(table) => table,
            None => return false,
        };
        let meta = match table.slots.get_mut(process) {
            Some(meta) => meta,
            None => return false,
        };
        (meta.shared.take(), meta.dma.take(), meta.surface.take())
    };
    if shared.is_some() || dma.is_some() || surface.is_some() {
        let mut objects = OBJECTS.lock();
        if let Some(state) = objects.as_mut() {
            if let Some(slot) = shared {
                state.detach_shared_slot(slot);
            }
            if let Some(slot) = dma {
                state.detach_dma_slot(slot);
            }
            if let Some(slot) = surface {
                state.detach_dma_slot(slot);
            }
        }
    }
    true
}

pub fn mark_exited(process: usize, code: u32) -> bool {
    let mut waiters = [None; MAX_PROCESS_WAITERS];
    let mut waiter_count = 0usize;
    let mut pending = [None; CAPS_PER_PROCESS];
    let mut pending_count = 0usize;
    #[cfg(feature = "task-smoke")]
    let mut parent_slot: Option<usize> = None;
    {
        let mut processes = PROCESSES.lock();
        let table = match processes.as_mut() {
            Some(table) => table,
            None => return false,
        };
        let meta = match table.slots.get_mut(process) {
            Some(meta) => meta,
            None => return false,
        };
        if !meta.active || meta.state != ProcessState::Running {
            return false;
        }
        let parent_pid = meta.ppid;
        meta.state = ProcessState::Exited;
        meta.exit_code = code;
        while let Some(id) = meta.waiters.pop() {
            if waiter_count < waiters.len() {
                waiters[waiter_count] = Some(id);
                waiter_count += 1;
            }
        }
        let object_alive = if let Some(object_id) = meta.process_object {
            let objects = OBJECTS.lock();
            objects
                .as_ref()
                .map(|state| state.objects.lookup(object_id).is_ok())
                .unwrap_or(false)
        } else {
            false
        };
        if !object_alive {
            meta.process_object = None;
            let caps_lock = match CAPS.get(process) {
                Some(caps) => caps,
                None => return false,
            };
            let mut caps = caps_lock.lock();
            let mut objects = OBJECTS.lock();
            let state = match objects.as_mut() {
                Some(state) => state,
                None => return false,
            };
            if let Some(slot) = meta.shared.take() {
                state.detach_shared_slot(slot);
            }
            if let Some(slot) = meta.dma.take() {
                state.detach_dma_slot(slot);
            }
            if let Some(slot) = meta.surface.take() {
                state.detach_dma_slot(slot);
            }
            let mut reports = [None; CAPS_PER_PROCESS];
            let count = caps.release_all_report(&mut state.objects, &mut reports);
            for info in reports.iter().take(count).flatten() {
                if let Some(child) = cleanup_object_locked(state, *info) {
                    if pending_count < pending.len() {
                        pending[pending_count] = Some(child);
                        pending_count += 1;
                    }
                }
            }
            meta.active = false;
            meta.state = ProcessState::Running;
            meta.exit_code = 0;
        }
        #[cfg(feature = "task-smoke")]
        if parent_pid != 0 {
            let mut index = 0usize;
            while index < table.slots.len() {
                if table.slots[index].active && table.slots[index].pid == parent_pid {
                    parent_slot = Some(index);
                    break;
                }
                index += 1;
            }
        }
    }
    #[cfg(feature = "task-smoke")]
    if let Some(parent) = parent_slot {
        if crate::upcall::signal_event(parent, crate::upcall::EVENT_CHILD_EXIT) {
            let _ = crate::sched::wake_process(parent);
        }
    }
    for waiter in waiters.iter().take(waiter_count).flatten() {
        let _ = crate::sched::wake_thread(*waiter);
    }
    for child in pending.iter().take(pending_count).flatten() {
        maybe_release_process(*child);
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

#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
fn clone_fork_capabilities(parent: usize, child: usize) -> SysResult<()> {
    let clone = {
        let caps_lock = CAPS.get(parent).ok_or(Error::NotFound)?;
        let caps = caps_lock.lock();
        let mut objects = OBJECTS.lock();
        let state = objects.as_mut().ok_or(Error::Internal)?;
        caps.clone_for_fork(&mut state.objects)?
    };
    let caps_lock = CAPS.get(child).ok_or(Error::NotFound)?;
    let mut caps = caps_lock.lock();
    let mut objects = OBJECTS.lock();
    let state = objects.as_mut().ok_or(Error::Internal)?;
    caps.replace_with_clone(clone, &mut state.objects);
    Ok(())
}

/// Fork a user process on arm64: clone its address space, inherit the fixed
/// bootstrap capability slots, attach a process handle for the parent, and
/// create a child thread from the saved trap frame. POSIX PID policy is not
/// part of the kernel; the parent receives a native process handle.
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub fn fork_child(parent: usize, address_space: usize, frame: usize) -> SysResult<Handle> {
    let child = create_process().ok_or(Error::OutOfMemory)?;
    inherit_anonymous_pages(parent, child);
    if let Some(parent_pid) = process_id(parent) {
        set_process_ppid(child, parent_pid);
    }
    if let Err(error) = clone_fork_capabilities(parent, child) {
        destroy_process(child);
        crate::arch::destroy_user_address_space(address_space);
        return Err(error);
    }
    let handle = match attach_process_object(parent, child) {
        Ok(handle) => handle,
        Err(error) => {
            destroy_process(child);
            crate::arch::destroy_user_address_space(address_space);
            return Err(error);
        }
    };
    let thread = crate::sched::create_user_thread_for_process_clone(1, child, address_space, frame);
    if thread.is_none() {
        let _ = revoke_cap(parent, handle);
        destroy_process(child);
        crate::arch::destroy_user_address_space(address_space);
        return Err(Error::OutOfMemory);
    }
    Ok(handle)
}

/// Spawn a static ELF from the initrd as a child of `parent`. The returned
/// handle names a `Process` object with WAIT/DUPLICATE/MANAGE rights.
pub fn spawn_child(
    parent: usize,
    name: &[u8],
    cap0: Option<Handle>,
    cap1: Option<Handle>,
    cap2: Option<Handle>,
    cap3: Option<Handle>,
) -> SysResult<Handle> {
    spawn_child_caps(
        parent,
        name,
        [cap0, cap1, cap2, cap3, None, None, None, None],
    )
}

pub fn spawn_child_caps(
    parent: usize,
    name: &[u8],
    handles: [Option<Handle>; 8],
) -> SysResult<Handle> {
    let (address_space, entry) = load_named_image(name)?;
    let child = match create_process() {
        Some(child) => child,
        None => {
            crate::arch::destroy_user_address_space(address_space);
            return Err(Error::OutOfMemory);
        }
    };
    if let Some(parent_pid) = process_id(parent) {
        set_process_ppid(child, parent_pid);
    }
    if let Err(error) = install_initial_caps(parent, child, handles) {
        destroy_process(child);
        crate::arch::destroy_user_address_space(address_space);
        return Err(error);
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
        capax_abi::USER_STACK_TOP_64,
    );
    if thread.is_none() {
        let _ = revoke_cap(parent, handle);
        destroy_process(child);
        crate::arch::destroy_user_address_space(address_space);
        return Err(Error::OutOfMemory);
    }
    Ok(handle)
}
