//! Kernel thread lifecycle and scheduler entry points.
//!
//! The policy engine is `capax_kernel_core::sched`. This module supplies the
//! kernel-side stacks, trap contexts, thread startup/exit, and the timer
//! preemption hook. It is feature-gated while the scheduler is being brought
//! up on each target.

#[cfg(all(
    feature = "smp-sched-smoke",
    any(
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "arm"
    )
))]
use core::sync::atomic::AtomicUsize;
use core::sync::atomic::{AtomicBool, Ordering};

use capax_abi::MAX_CPUS;
use capax_kernel_core::alloc::PAGE_SIZE;
use capax_kernel_core::runqueue::RunQueue;
#[cfg(feature = "task-smoke")]
use capax_kernel_core::sched::NO_PROCESS;
use capax_kernel_core::sched::{ThreadId, ThreadKind, ThreadResources, ThreadState, PRIORITY_IDLE};
use capax_kernel_core::thread::ThreadTable;

use crate::sync::IrqLock;

const THREAD_STACK_PAGES: usize = 4;
const KERNEL_THREADS: usize = 64;

// Lock order: THREADS -> RUNQUEUES[cpu]. No path takes a run-queue lock and
// then the thread-table lock. Process/capability/object locks may nest outside
// THREADS when they call wake_thread.
static THREADS: IrqLock<ThreadTable<KERNEL_THREADS>> = IrqLock::new(ThreadTable::new());
static RUNQUEUES: [IrqLock<RunQueue>; MAX_CPUS] = [
    IrqLock::new(RunQueue::new()),
    IrqLock::new(RunQueue::new()),
    IrqLock::new(RunQueue::new()),
    IrqLock::new(RunQueue::new()),
];

fn runqueue(cpu: usize) -> &'static IrqLock<RunQueue> {
    match RUNQUEUES.get(cpu) {
        Some(queue) => queue,
        None => {
            crate::console::print(format_args!("capax: CPU run queue missing\n"));
            crate::arch::halt_forever()
        }
    }
}

fn mark_thread_dead(id: ThreadId) {
    let mut threads = THREADS.lock();
    let cpu = threads.cpu(id);
    if !threads.mark_dead(id) {
        return;
    }
    if let Some(cpu) = cpu {
        if let Some(queue) = RUNQUEUES.get(cpu) {
            queue.lock().remove_ready(id);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn publish_thread_on(
    cpu: usize,
    id: ThreadId,
    context: usize,
    stack_top: u64,
    entry: usize,
    arg: usize,
    address_space: usize,
    process: Option<usize>,
) -> bool {
    let mut threads = THREADS.lock();
    if threads.state(id) != Some(ThreadState::Reserved) {
        return false;
    }
    if let Some(process) = process {
        if !threads.set_process(id, process) {
            return false;
        }
    }
    if !threads.publish(id, context, stack_top, entry, arg, address_space) {
        return false;
    }
    let priority = match threads.priority(id) {
        Some(priority) => priority,
        None => return false,
    };
    let kind = threads.kind(id);
    let mut queue = runqueue(cpu).lock();
    if !queue.enqueue(id, priority) {
        return false;
    }
    if kind == Some(ThreadKind::Idle) {
        queue.set_idle(id);
    }
    true
}

fn reclaim_one_dead_locked(threads: &mut ThreadTable<KERNEL_THREADS>) -> Option<ThreadResources> {
    let mut excluded = [None; 2 * MAX_CPUS];
    let mut cpu = 0usize;
    while cpu < MAX_CPUS {
        let queue = runqueue(cpu).lock();
        excluded[cpu * 2] = queue.current();
        excluded[cpu * 2 + 1] = queue.idle();
        cpu += 1;
    }
    let id = threads.first_dead_excluding_any(&excluded)?;
    let owner = threads.cpu(id)?;
    let resources = threads.reclaim(id)?;
    if owner < MAX_CPUS {
        runqueue(owner).lock().remove_ready(id);
    }
    Some(resources)
}

fn current_cpu() -> usize {
    match crate::percpu::current_index() {
        Some(cpu) => cpu,
        None => {
            crate::console::print(format_args!("capax: CPU not in topology\n"));
            crate::arch::halt_forever()
        }
    }
}

fn kick_cpu(cpu: usize) {
    if cpu != current_cpu() && crate::percpu::is_online(cpu) {
        let _ = crate::smp::send_reschedule_ipi(cpu);
    }
}

/// Release the kernel-owned resources of a reclaimed thread after it has been
/// switched out: its kernel stack and, for a user thread, its private user
/// address space. The thread must not be the current thread when this runs.
fn release_thread_resources(resources: ThreadResources) {
    let stack_bytes = (THREAD_STACK_PAGES * PAGE_SIZE) as u64;
    if resources.stack_top() >= stack_bytes {
        let base = resources.stack_top() - stack_bytes;
        crate::memory::free_zeroed_pages(base, THREAD_STACK_PAGES);
    }
    #[cfg(feature = "task-smoke")]
    if resources.owns_address_space() && resources.address_space() != 0 {
        crate::arch::destroy_user_address_space(resources.address_space());
    }
}

#[cfg(feature = "task-smoke")]
fn activate(threads: &ThreadTable<KERNEL_THREADS>, id: ThreadId) {
    if let Some(stack_top) = threads.stack_top(id) {
        let address_space = threads.address_space(id).unwrap_or(0);
        crate::arch::sched_activate(address_space, stack_top);
        crate::arch::sched_set_tls(threads.tls(id).unwrap_or(0));
    }
}

/// Give the generic upcall mechanism a chance to rewrite the selected user
/// trap frame before the architecture resumes it. The thread-table lock is
/// held here; upcall state has a separate lock and never wakes a thread while
/// holding it.
#[cfg(feature = "task-smoke")]
fn selected_context(
    threads: &ThreadTable<KERNEL_THREADS>,
    next: ThreadId,
    context: usize,
) -> usize {
    if let Some(process) = threads.process(next) {
        if process != NO_PROCESS {
            crate::upcall::deliver(process, context);
        }
    }
    context
}
static WORKER_ONE_STARTED: AtomicBool = AtomicBool::new(false);
static WORKER_TWO_RAN: AtomicBool = AtomicBool::new(false);

/// Allocate a kernel stack, let the architecture build the initial trap frame,
/// and publish the thread into the current CPU's ready queue.
pub fn create_thread(kind: ThreadKind, priority: u8, entry: usize, arg: usize) -> Option<ThreadId> {
    create_thread_on(current_cpu(), kind, priority, entry, arg)
}

/// Create a kernel/idle thread pinned to a specific CPU.
pub fn create_thread_on(
    cpu: usize,
    kind: ThreadKind,
    priority: u8,
    entry: usize,
    arg: usize,
) -> Option<ThreadId> {
    if cpu >= MAX_CPUS {
        return None;
    }
    let id = {
        let mut threads = THREADS.lock();
        let id = threads.reserve(priority, kind)?;
        if !threads.set_cpu(id, cpu) {
            threads.mark_dead(id);
            return None;
        }
        id
    };
    let stack = match crate::memory::alloc_zeroed_pages(THREAD_STACK_PAGES) {
        Some(stack) => stack,
        None => {
            mark_thread_dead(id);
            return None;
        }
    };
    let stack_top = stack + (THREAD_STACK_PAGES * PAGE_SIZE) as u64;
    let context = match crate::arch::sched_build_context(id.raw() as usize, entry, arg, stack_top) {
        Some(context) => context,
        None => {
            mark_thread_dead(id);
            return None;
        }
    };
    if !publish_thread_on(cpu, id, context, stack_top, entry, arg, 0, None) {
        mark_thread_dead(id);
        return None;
    }
    kick_cpu(cpu);
    Some(id)
}

/// Create a user thread bound to an existing process on the current CPU.
/// The caller owns the process slot until this succeeds; failures leave the
/// process slot for the caller to destroy.
#[cfg(feature = "task-smoke")]
pub fn create_user_thread_for_process(
    priority: u8,
    process: usize,
    address_space: usize,
    user_entry: u64,
    user_stack: u64,
) -> Option<ThreadId> {
    create_user_thread_for_process_on(
        current_cpu(),
        priority,
        process,
        address_space,
        user_entry,
        user_stack,
    )
}

/// Create a user thread bound to an existing process on a specific CPU.
#[cfg(feature = "task-smoke")]
pub fn create_user_thread_for_process_on(
    cpu: usize,
    priority: u8,
    process: usize,
    address_space: usize,
    user_entry: u64,
    user_stack: u64,
) -> Option<ThreadId> {
    if cpu >= MAX_CPUS {
        return None;
    }
    let id = {
        let mut threads = THREADS.lock();
        let id = threads.reserve(priority, ThreadKind::User)?;
        if !threads.set_cpu(id, cpu) {
            threads.mark_dead(id);
            return None;
        }
        id
    };
    let stack = match crate::memory::alloc_zeroed_pages(THREAD_STACK_PAGES) {
        Some(stack) => stack,
        None => {
            mark_thread_dead(id);
            return None;
        }
    };
    let stack_top = stack + (THREAD_STACK_PAGES * PAGE_SIZE) as u64;
    let context = match crate::arch::sched_build_user_context(
        id.index(),
        user_entry,
        user_stack,
        stack_top,
    ) {
        Some(context) => context,
        None => {
            mark_thread_dead(id);
            return None;
        }
    };
    if !publish_thread_on(
        cpu,
        id,
        context,
        stack_top,
        user_entry as usize,
        0,
        address_space,
        Some(process),
    ) {
        mark_thread_dead(id);
        return None;
    }
    kick_cpu(cpu);
    Some(id)
}

/// Create an additional user thread in an existing process with a TLS/thread
/// pointer. The thread does not own the shared address space.
#[cfg(feature = "task-smoke")]
pub fn create_user_thread_for_process_tls(
    priority: u8,
    process: usize,
    address_space: usize,
    user_entry: u64,
    user_stack: u64,
    tls: usize,
) -> Option<ThreadId> {
    create_user_thread_for_process_tls_on(
        current_cpu(),
        priority,
        process,
        address_space,
        user_entry,
        user_stack,
        tls,
    )
}

#[cfg(feature = "task-smoke")]
pub fn create_user_thread_for_process_tls_on(
    cpu: usize,
    priority: u8,
    process: usize,
    address_space: usize,
    user_entry: u64,
    user_stack: u64,
    tls: usize,
) -> Option<ThreadId> {
    if cpu >= MAX_CPUS {
        return None;
    }
    let id = {
        let mut threads = THREADS.lock();
        let id = threads.reserve(priority, ThreadKind::User)?;
        if !threads.set_tls(id, tls) || !threads.set_address_space_owner(id, false) {
            threads.mark_dead(id);
            return None;
        }
        if !threads.set_cpu(id, cpu) {
            threads.mark_dead(id);
            return None;
        }
        id
    };
    let stack = match crate::memory::alloc_zeroed_pages(THREAD_STACK_PAGES) {
        Some(stack) => stack,
        None => {
            mark_thread_dead(id);
            return None;
        }
    };
    let stack_top = stack + (THREAD_STACK_PAGES * PAGE_SIZE) as u64;
    let context = match crate::arch::sched_build_user_context(
        id.index(),
        user_entry,
        user_stack,
        stack_top,
    ) {
        Some(context) => context,
        None => {
            mark_thread_dead(id);
            return None;
        }
    };
    if !publish_thread_on(
        cpu,
        id,
        context,
        stack_top,
        user_entry as usize,
        0,
        address_space,
        Some(process),
    ) {
        mark_thread_dead(id);
        return None;
    }
    kick_cpu(cpu);
    Some(id)
}

/// Clone the current user trap frame into a new thread for a forked process.
#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
pub fn create_user_thread_for_process_clone(
    priority: u8,
    process: usize,
    address_space: usize,
    frame: usize,
) -> Option<ThreadId> {
    create_user_thread_for_process_clone_on(current_cpu(), priority, process, address_space, frame)
}

#[cfg(all(feature = "task-smoke", target_arch = "aarch64"))]
fn create_user_thread_for_process_clone_on(
    cpu: usize,
    priority: u8,
    process: usize,
    address_space: usize,
    frame: usize,
) -> Option<ThreadId> {
    if cpu >= MAX_CPUS {
        return None;
    }
    let id = {
        let mut threads = THREADS.lock();
        let id = threads.reserve(priority, ThreadKind::User)?;
        if !threads.set_cpu(id, cpu) {
            threads.mark_dead(id);
            return None;
        }
        id
    };
    let stack = match crate::memory::alloc_zeroed_pages(THREAD_STACK_PAGES) {
        Some(stack) => stack,
        None => {
            mark_thread_dead(id);
            return None;
        }
    };
    let stack_top = stack + (THREAD_STACK_PAGES * PAGE_SIZE) as u64;
    let context = match crate::arch::sched_build_cloned_user_context(id.index(), frame, stack_top) {
        Some(context) => context,
        None => {
            mark_thread_dead(id);
            return None;
        }
    };
    if !publish_thread_on(
        cpu,
        id,
        context,
        stack_top,
        0,
        0,
        address_space,
        Some(process),
    ) {
        mark_thread_dead(id);
        return None;
    }
    kick_cpu(cpu);
    Some(id)
}

/// Create a fresh process and a user thread bound to it.
#[cfg(feature = "task-smoke")]
pub fn create_user_thread(
    priority: u8,
    address_space: usize,
    user_entry: u64,
    user_stack: u64,
) -> Option<ThreadId> {
    let process = crate::process::create_process()?;
    match create_user_thread_for_process(priority, process, address_space, user_entry, user_stack) {
        Some(id) => Some(id),
        None => {
            crate::process::destroy_process(process);
            None
        }
    }
}

/// Return the private address-space root of the currently running thread.
#[cfg(feature = "task-smoke")]
pub fn current_address_space() -> Option<usize> {
    let threads = THREADS.lock();
    let current = runqueue(current_cpu()).lock().current()?;
    threads.address_space(current)
}

/// Install a new private address-space root on the current thread. Exec uses
/// this before switching CR3/TTBR0 so the scheduler's next activation agrees
/// with the active root.
#[cfg(feature = "task-smoke")]
pub fn set_current_address_space(address_space: usize) -> bool {
    let mut threads = THREADS.lock();
    let current = match runqueue(current_cpu()).lock().current() {
        Some(id) => id,
        None => return false,
    };
    threads.set_address_space(current, address_space)
}

/// Return the currently running thread id.
#[cfg(feature = "task-smoke")]
pub fn current_thread() -> Option<ThreadId> {
    runqueue(current_cpu()).lock().current()
}

/// Set the current thread's TLS/thread pointer in metadata and hardware.
#[cfg(feature = "task-smoke")]
pub fn set_current_thread_tls(tls: usize) -> bool {
    let id = match current_thread() {
        Some(id) => id,
        None => return false,
    };
    {
        let mut threads = THREADS.lock();
        if !threads.set_tls(id, tls) {
            return false;
        }
    }
    crate::arch::sched_set_tls(tls);
    true
}

#[cfg(feature = "task-smoke")]
pub fn current_thread_tls() -> Option<usize> {
    let id = current_thread()?;
    THREADS.lock().tls(id)
}

/// Terminate only the calling thread. If it is the last live thread of the
/// process, the process is marked exited with `status` first.
#[cfg(feature = "task-smoke")]
pub fn thread_exit_current(context: usize, status: u32) -> usize {
    let thread = match current_thread() {
        Some(id) => id,
        None => return terminate_current(context),
    };
    let process = current_process();
    let last = match process {
        Some(process) => {
            let threads = THREADS.lock();
            !threads.has_other_thread(process, thread)
        }
        None => true,
    };
    if last {
        if let Some(process) = process {
            crate::process::mark_exited(process, status);
        }
    }
    terminate_current(context)
}

/// Query a thread's scheduler state. Used by the cross-core wakeup smoke and
/// the monotonic sleep queue to wake only threads that have reached Blocked.
#[cfg(feature = "task-smoke")]
pub fn thread_state(id: ThreadId) -> Option<ThreadState> {
    THREADS.lock().state(id)
}

/// Test-only worker for the cross-core notification wakeup smoke. It waits
/// until the target user thread is blocked, then signals the last notification
/// and lets the normal wake/IPI path resume that thread.
#[cfg(feature = "smp-ipc-smoke")]
pub extern "C" fn smp_ipc_worker(user_raw: usize) {
    let user = ThreadId::from_raw(user_raw as u32);
    loop {
        match thread_state(user) {
            Some(ThreadState::Blocked) => break,
            Some(ThreadState::Dead) | None => {
                crate::console::print(format_args!("capax: smp ipc user gone\n"));
                return;
            }
            _ => core::hint::spin_loop(),
        }
    }
    crate::console::print(format_args!(
        "capax: smp ipc signal cpu={}\n",
        crate::percpu::current_index().unwrap_or(99)
    ));
    if !crate::process::signal_last_notification(1) {
        crate::console::print(format_args!("capax: smp ipc signal failed\n"));
    }
}

/// Wake a blocked thread by id. The owner CPU's run queue receives the thread
/// and the target CPU is kicked with a reschedule IPI when needed. Kernel
/// object paths call this while holding the process/object lock.
#[cfg(feature = "task-smoke")]
pub fn wake_thread(id: ThreadId) -> bool {
    let target = {
        let mut threads = THREADS.lock();
        let target = match threads.cpu(id) {
            Some(cpu) if cpu < MAX_CPUS => cpu,
            _ => return false,
        };
        let priority = match threads.wake(id) {
            Some(priority) => priority,
            None => return false,
        };
        let mut queue = runqueue(target).lock();
        if !queue.enqueue(id, priority) {
            return false;
        }
        if target == current_cpu() {
            queue.mark_need_resched();
        }
        target
    };
    kick_cpu(target);
    true
}

/// Wake the live user thread bound to a process, if any. Used after setting
/// generic upcall pending bits; a running thread is left to the scheduler.
#[cfg(feature = "task-smoke")]
pub fn wake_process(process: usize) -> bool {
    let id = {
        let threads = THREADS.lock();
        threads.thread_for_process(process)
    };
    match id {
        Some(id) => wake_thread(id),
        None => false,
    }
}

/// Block the current thread on the executing CPU and switch to the next
/// runnable frame. The caller holds no scheduler lock; the current trap frame
/// remains the blocked thread's saved context.
#[cfg(feature = "task-smoke")]
pub fn block_current(context: usize) -> usize {
    block_current_on(current_cpu(), context)
}

#[cfg(feature = "task-smoke")]
pub fn block_current_on(cpu: usize, context: usize) -> usize {
    let mut threads = THREADS.lock();
    let mut queue = runqueue(cpu).lock();
    let current = match queue.current() {
        Some(id) => id,
        None => crate::arch::halt_forever(),
    };
    if !threads.block(current) {
        crate::arch::halt_forever();
    }
    let next = match queue.preempt(&mut *threads, context) {
        Some(id) => id,
        None => crate::arch::halt_forever(),
    };
    activate(&threads, next);
    match threads.context(next) {
        Some(context) => selected_context(&threads, next, context),
        None => crate::arch::halt_forever(),
    }
}

/// Return the process bound to the currently running thread, if any.
#[cfg(feature = "task-smoke")]
pub fn current_process() -> Option<usize> {
    let threads = THREADS.lock();
    let current = runqueue(current_cpu()).lock().current()?;
    let process = threads.process(current)?;
    if process == NO_PROCESS {
        None
    } else {
        Some(process)
    }
}

/// Create the low-priority idle thread used by the user-task smoke.
#[cfg(feature = "task-smoke")]
pub fn create_task_idle_thread() -> Option<ThreadId> {
    create_thread(
        ThreadKind::Idle,
        PRIORITY_IDLE,
        task_idle_thread as usize,
        0,
    )
}

#[cfg(feature = "task-smoke")]
extern "C" fn task_idle_thread(_arg: usize) {
    crate::console::print(format_args!("capax: task idle ticks={}\n", ticks()));
    loop {
        crate::arch::sched_wait_for_interrupt();
    }
}

/// Create the same-priority kernel worker used by the user-timer preemption
/// test. The user task is created first, so it starts first and the timer must
/// preempt it before this worker can run.
#[cfg(feature = "task-timer-smoke")]
pub fn create_timer_worker_thread() -> Option<ThreadId> {
    create_thread(ThreadKind::Kernel, 1, timer_worker as usize, 0)
}

#[cfg(feature = "task-timer-smoke")]
extern "C" fn timer_worker(_arg: usize) {
    crate::console::print(format_args!("capax: timer worker\n"));
    exit_current()
}

/// Record the current process exit status and terminate its user thread.
/// Fault paths use status 139 (128 + SIGSEGV-like code).
#[cfg(feature = "task-smoke")]
pub fn terminate_current_with_status(context: usize, status: u32) -> usize {
    if let Some(process) = current_process() {
        crate::process::mark_exited(process, status);
    }
    terminate_current(context)
}

/// Terminate the current user thread while returning the next trap frame.
/// Unlike `exit_current` (the kernel-thread exit path), this completes the
/// switch in the current trap, so a user exit/fault does not wait for a tick.
#[cfg(feature = "task-smoke")]
pub fn terminate_current(context: usize) -> usize {
    terminate_current_on(current_cpu(), context)
}

#[cfg(feature = "task-smoke")]
pub fn terminate_current_on(cpu: usize, context: usize) -> usize {
    let mut threads = THREADS.lock();
    let mut queue = runqueue(cpu).lock();
    let current = match queue.current() {
        Some(id) => id,
        None => crate::arch::halt_forever(),
    };
    let _ = threads.mark_dead(current);
    let next = match queue.preempt(&mut *threads, context) {
        Some(id) => id,
        None => crate::arch::halt_forever(),
    };
    activate(&threads, next);
    match threads.context(next) {
        Some(context) => selected_context(&threads, next, context),
        None => crate::arch::halt_forever(),
    }
}

/// Rust entry called by the architecture's first-time thread trampoline.
/// The architecture passes the thread id in its first argument register.
#[no_mangle]
pub extern "C" fn capax_thread_start(id: usize) -> ! {
    start_thread(ThreadId::from_raw(id as u32))
}

/// First-time trampoline for architectures that do not pass the thread id in a
/// register (for example i386 cdecl). The scheduler's current thread is the
/// one that was just switched in.
#[no_mangle]
pub extern "C" fn capax_thread_start_current() -> ! {
    let id = {
        let queue = runqueue(current_cpu()).lock();
        match queue.current() {
            Some(id) => id,
            None => crate::arch::halt_forever(),
        }
    };
    start_thread(id)
}

fn start_thread(id: ThreadId) -> ! {
    let (entry, arg) = {
        let threads = THREADS.lock();
        match (threads.entry(id), threads.arg(id)) {
            (Some(entry), Some(arg)) => (entry, arg),
            _ => crate::arch::halt_forever(),
        }
    };
    // SAFETY: kernel threads are created with `extern "C" fn(usize)` entries.
    // The address and argument were stored by `create_thread` and are never
    // user-controlled.
    let entry: extern "C" fn(usize) = unsafe { core::mem::transmute(entry) };
    entry(arg);
    exit_current()
}

/// Mark the current thread dead and park this stack until the next timer tick
/// switches to a runnable thread. The trap frame of the parked stack is saved
/// by the architecture after the tick; dead threads are never requeued.
pub fn exit_current() -> ! {
    {
        let mut threads = THREADS.lock();
        let queue = runqueue(current_cpu()).lock();
        if let Some(current) = queue.current() {
            let _ = threads.mark_dead(current);
        }
    }
    loop {
        crate::arch::sched_wait_for_interrupt();
    }
}

/// Timer preemption hook for the executing CPU.
pub fn on_timer(context: usize) -> usize {
    on_timer_cpu(current_cpu(), context)
}

/// Timer preemption hook for a specific CPU. `context` is the address of that
/// CPU's current thread trap frame. Returns the trap frame to resume.
pub fn on_timer_cpu(cpu: usize, context: usize) -> usize {
    switch_cpu(cpu, context, true)
}

/// Reschedule IPI hook: switch without advancing the timer tick.
pub fn reschedule_cpu(cpu: usize, context: usize) -> usize {
    switch_cpu(cpu, context, false)
}

/// Whether the current CPU has a pending reschedule request.
pub fn need_resched_current() -> bool {
    runqueue(current_cpu()).lock().need_resched()
}

/// Reschedule the current CPU without advancing the timer tick.
pub fn reschedule_current(context: usize) -> usize {
    reschedule_cpu(current_cpu(), context)
}

fn switch_cpu(cpu: usize, context: usize, count_tick: bool) -> usize {
    #[cfg(feature = "task-tlb-smoke")]
    let mut shootdown_root = None;
    let released = {
        let mut threads = THREADS.lock();
        let released = reclaim_one_dead_locked(&mut threads);
        let mut queue = runqueue(cpu).lock();
        if count_tick {
            queue.tick();
            crate::percpu::note_monotonic_tick(cpu);
            #[cfg(feature = "task-tlb-smoke")]
            if let Some(current) = queue.current() {
                if let Some(root) = threads.address_space(current) {
                    shootdown_root = Some(root);
                }
            }
        }
        released
    };
    // Shoot down while the current thread's address space is still active.
    // `preempt`/`activate` below may switch to another root, so doing this
    // after activation could skip the local invalidation on this CPU.
    #[cfg(feature = "task-tlb-smoke")]
    if let Some(root) = shootdown_root {
        crate::tlb_test::after_tick(root);
    }
    #[cfg(feature = "task-smoke")]
    if count_tick {
        crate::sleep::wake_due(crate::percpu::monotonic_ticks() as u64);
    }
    let next_context = {
        let mut threads = THREADS.lock();
        let mut queue = runqueue(cpu).lock();
        let next = match queue.preempt(&mut *threads, context) {
            Some(id) => id,
            None => crate::arch::halt_forever(),
        };
        #[cfg(feature = "task-smoke")]
        activate(&threads, next);
        match threads.context(next) {
            Some(context) => {
                #[cfg(feature = "task-smoke")]
                {
                    selected_context(&threads, next, context)
                }
                #[cfg(not(feature = "task-smoke"))]
                {
                    context
                }
            }
            None => crate::arch::halt_forever(),
        }
    };
    if let Some(resources) = released {
        release_thread_resources(resources);
    }
    next_context
}

/// Cross-core TLB shootdown wrapper used by the unmap/test paths.
#[cfg(feature = "sched-smoke")]
pub fn tlb_shootdown(root: usize, vaddr: usize, length: usize) -> crate::tlb::ShootdownStats {
    crate::tlb::shootdown(root, vaddr, length)
}

pub fn ticks() -> u64 {
    runqueue(current_cpu()).lock().ticks()
}

/// Enter the scheduler on a specific CPU from a boot/secondary stack.
pub fn start_cpu(cpu: usize) -> ! {
    let context = {
        let mut threads = THREADS.lock();
        let mut queue = runqueue(cpu).lock();
        let next = match queue.start(&mut *threads) {
            Some(id) => id,
            None => crate::arch::halt_forever(),
        };
        #[cfg(feature = "task-smoke")]
        activate(&threads, next);
        match threads.context(next) {
            Some(context) => {
                #[cfg(feature = "task-smoke")]
                {
                    selected_context(&threads, next, context)
                }
                #[cfg(not(feature = "task-smoke"))]
                {
                    context
                }
            }
            None => crate::arch::halt_forever(),
        }
    };
    crate::arch::sched_start_context(context)
}

/// Enter the scheduler from the boot stack. Never returns.
pub fn start() -> ! {
    start_cpu(current_cpu())
}

#[cfg(feature = "sched-smoke")]
extern "C" fn secondary_idle_thread(_arg: usize) {
    loop {
        crate::arch::sched_wait_for_interrupt();
        #[cfg(target_arch = "arm")]
        if let Some(index) = crate::percpu::current_index() {
            if crate::percpu::claim_timer_announce(index) {
                crate::console::print(format_args!("capax: cpu {} timer ok\n", index));
            }
        }
    }
}

/// Create this CPU's idle thread and enter its scheduler. Called by AP entry
/// after per-CPU GIC/timer setup.
#[cfg(feature = "sched-smoke")]
pub fn start_secondary_cpu(cpu: usize) -> ! {
    if create_thread_on(
        cpu,
        ThreadKind::Idle,
        PRIORITY_IDLE,
        secondary_idle_thread as usize,
        0,
    )
    .is_none()
    {
        crate::arch::halt_forever();
    }
    start_cpu(cpu)
}

extern "C" fn worker_one(_arg: usize) {
    WORKER_ONE_STARTED.store(true, Ordering::Release);
    while !WORKER_TWO_RAN.load(Ordering::Acquire) {
        core::hint::spin_loop();
    }
    crate::console::print(format_args!("capax: sched preempt ok\n"));
}

extern "C" fn worker_two(_arg: usize) {
    while !WORKER_ONE_STARTED.load(Ordering::Acquire) {
        core::hint::spin_loop();
    }
    crate::console::print(format_args!("capax: sched worker=2\n"));
    WORKER_TWO_RAN.store(true, Ordering::Release);
}

extern "C" fn idle_thread(_arg: usize) {
    crate::console::print(format_args!("capax: sched idle ticks={}\n", ticks()));
    loop {
        crate::arch::sched_wait_for_interrupt();
    }
}

/// Bring up the scheduler smoke: one idle thread and two equal-priority worker
/// threads. Worker one spins until worker two has run; only timer preemption
/// can make that happen. Both workers exit and the idle thread prints the
/// final marker.
pub fn run_smoke() -> ! {
    crate::arch::sched_prepare();
    crate::console::print(format_args!("capax: sched starting\n"));
    if create_thread(ThreadKind::Idle, PRIORITY_IDLE, idle_thread as usize, 0).is_none() {
        panic!("sched: failed to create idle thread");
    }
    if create_thread(ThreadKind::Kernel, 1, worker_one as usize, 0).is_none() {
        panic!("sched: failed to create worker one");
    }
    if create_thread(ThreadKind::Kernel, 1, worker_two as usize, 0).is_none() {
        panic!("sched: failed to create worker two");
    }
    start()
}

#[cfg(all(
    feature = "smp-sched-smoke",
    any(
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "arm"
    )
))]
static AP_WORKERS_DONE: AtomicUsize = AtomicUsize::new(0);
#[cfg(all(
    feature = "smp-sched-smoke",
    any(
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "arm"
    )
))]
static AP_WORKER_TARGET: AtomicUsize = AtomicUsize::new(0);

#[cfg(all(
    feature = "smp-sched-smoke",
    any(
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "arm"
    )
))]
extern "C" fn smp_ap_worker(cpu: usize) {
    crate::console::print(format_args!("capax: cpu {} sched worker\n", cpu));
    AP_WORKERS_DONE.fetch_add(1, Ordering::AcqRel);
}

#[cfg(all(
    feature = "smp-sched-smoke",
    any(
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "arm"
    )
))]
extern "C" fn smp_waiter(_arg: usize) {
    let target = AP_WORKER_TARGET.load(Ordering::Acquire);
    while AP_WORKERS_DONE.load(Ordering::Acquire) < target {
        core::hint::spin_loop();
    }
    crate::console::print(format_args!("capax: smp sched ok\n"));
    crate::console::print(format_args!(
        "capax: smp ipi={}\n",
        crate::smp::reschedule_ipi_count()
    ));
}

#[cfg(all(
    feature = "smp-sched-smoke",
    any(
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "arm"
    )
))]
extern "C" fn smp_idle(_arg: usize) {
    loop {
        crate::arch::sched_wait_for_interrupt();
    }
}

#[cfg(feature = "smp-irq-tlb-smoke")]
const SMP_IRQ_TLB_ROUNDS: usize = 64;
#[cfg(feature = "smp-irq-tlb-smoke")]
static SMP_IRQ_TLB_DONE: AtomicUsize = AtomicUsize::new(0);
#[cfg(feature = "smp-irq-tlb-smoke")]
static SMP_IRQ_TLB_FAILURES: AtomicUsize = AtomicUsize::new(0);
#[cfg(feature = "smp-irq-tlb-smoke")]
static SMP_IRQ_TLB_INITIATOR_DONE: AtomicUsize = AtomicUsize::new(0);

/// CPU0 initiates repeated TLB shootdowns with local interrupts masked and
/// posts a reschedule IPI to one AP per round. Each AP keeps a worker runnable
/// so target TLB invalidations, timer preemption, and IPI handling all execute
/// under load.
#[cfg(feature = "smp-irq-tlb-smoke")]
extern "C" fn smp_irq_tlb_initiator(cpu: usize) {
    let root = crate::arch::tlb_current_root();
    let online = crate::percpu::online_count();
    let mut ok = root != 0;
    let mut round = 0usize;
    while ok && round < SMP_IRQ_TLB_ROUNDS {
        let flags = crate::arch::interrupts_disable();
        let stats = tlb_shootdown(root, 0x1000, 4096);
        crate::arch::interrupts_restore(flags);
        if stats.acks != online || stats.matched != online {
            ok = false;
            break;
        }
        if online > 1 {
            let target = 1 + (round % (online - 1));
            let _ = crate::smp::send_reschedule_ipi(target);
        }
        round += 1;
    }
    if !ok {
        SMP_IRQ_TLB_FAILURES.fetch_add(1, Ordering::AcqRel);
    }
    SMP_IRQ_TLB_INITIATOR_DONE.store(1, Ordering::Release);
    SMP_IRQ_TLB_DONE.fetch_add(1, Ordering::AcqRel);
    let _ = cpu;
}

#[cfg(feature = "smp-irq-tlb-smoke")]
extern "C" fn smp_irq_tlb_target_worker(cpu: usize) {
    while SMP_IRQ_TLB_INITIATOR_DONE.load(Ordering::Acquire) == 0 {
        core::hint::spin_loop();
    }
    let _ = cpu;
    SMP_IRQ_TLB_DONE.fetch_add(1, Ordering::AcqRel);
}

#[cfg(feature = "smp-irq-tlb-smoke")]
extern "C" fn smp_irq_tlb_waiter(workers: usize) {
    while SMP_IRQ_TLB_DONE.load(Ordering::Acquire) < workers {
        core::hint::spin_loop();
    }
    if SMP_IRQ_TLB_FAILURES.load(Ordering::Acquire) != 0 {
        crate::console::print(format_args!("capax: smp irq tlb stress failed\n"));
        return;
    }
    crate::console::print(format_args!(
        "capax: smp irq tlb stress ok rounds={} cpus={} ipi={}\n",
        SMP_IRQ_TLB_ROUNDS,
        workers,
        crate::smp::reschedule_ipi_count()
    ));
}

#[cfg(feature = "smp-irq-tlb-smoke")]
pub fn run_smp_irq_tlb_smoke() -> ! {
    crate::arch::sched_prepare();
    let online = crate::percpu::online_count();
    if online < 2 {
        panic!("smp irq tlb: requires at least two online CPUs");
    }
    if crate::arch::tlb_current_root() == 0 {
        panic!("smp irq tlb: kernel root unavailable");
    }
    if create_thread_on(0, ThreadKind::Kernel, 1, smp_irq_tlb_initiator as usize, 0).is_none() {
        panic!("smp irq tlb: failed to create initiator");
    }
    let mut cpu = 1usize;
    while cpu < MAX_CPUS {
        if crate::percpu::is_online(cpu)
            && create_thread_on(
                cpu,
                ThreadKind::Kernel,
                1,
                smp_irq_tlb_target_worker as usize,
                cpu,
            )
            .is_none()
        {
            panic!("smp irq tlb: failed to create target worker");
        }
        cpu += 1;
    }
    if create_thread_on(0, ThreadKind::Idle, PRIORITY_IDLE, smp_idle as usize, 0).is_none() {
        panic!("smp irq tlb: failed to create CPU0 idle thread");
    }
    if create_thread_on(
        0,
        ThreadKind::Kernel,
        2,
        smp_irq_tlb_waiter as usize,
        online,
    )
    .is_none()
    {
        panic!("smp irq tlb: failed to create waiter");
    }
    crate::console::print(format_args!("capax: smp irq tlb stress starting\n"));
    start_cpu(0)
}

#[cfg(feature = "smp-tlb-multi-smoke")]
const SMP_TLB_MULTI_ROUNDS: usize = 64;
#[cfg(feature = "smp-tlb-multi-smoke")]
static SMP_TLB_MULTI_READY: AtomicUsize = AtomicUsize::new(0);
#[cfg(feature = "smp-tlb-multi-smoke")]
static SMP_TLB_MULTI_DONE: AtomicUsize = AtomicUsize::new(0);
#[cfg(feature = "smp-tlb-multi-smoke")]
static SMP_TLB_MULTI_FAILURES: AtomicUsize = AtomicUsize::new(0);
#[cfg(feature = "smp-tlb-multi-smoke")]
static SMP_TLB_MULTI_ACKS: AtomicUsize = AtomicUsize::new(0);
#[cfg(feature = "smp-tlb-multi-smoke")]
static SMP_TLB_MULTI_MATCHED: AtomicUsize = AtomicUsize::new(0);
#[cfg(feature = "smp-tlb-multi-smoke")]
static SMP_TLB_MULTI_SHOOTS: AtomicUsize = AtomicUsize::new(0);

/// Every online CPU concurrently initiates cross-core TLB shootdowns. The
/// initiator threads do not mask interrupts around the request: the shootdown
/// path owns that mask, so a timer or reschedule IPI cannot preempt a holder
/// of the global TLB request lock.
#[cfg(feature = "smp-tlb-multi-smoke")]
extern "C" fn smp_tlb_multi_initiator(cpu: usize) {
    let root = crate::arch::tlb_current_root();
    let online = crate::percpu::online_count();
    let mut ok = root != 0 && online >= 2;
    SMP_TLB_MULTI_READY.fetch_add(1, Ordering::AcqRel);
    while SMP_TLB_MULTI_READY.load(Ordering::Acquire) < online {
        core::hint::spin_loop();
    }
    let mut round = 0usize;
    while ok && round < SMP_TLB_MULTI_ROUNDS {
        let stats = tlb_shootdown(root, 0x1000, 4096);
        SMP_TLB_MULTI_ACKS.fetch_add(stats.acks, Ordering::AcqRel);
        SMP_TLB_MULTI_MATCHED.fetch_add(stats.matched, Ordering::AcqRel);
        if stats.acks != online || stats.matched != online {
            ok = false;
            break;
        }
        SMP_TLB_MULTI_SHOOTS.fetch_add(1, Ordering::AcqRel);
        if online > 1 {
            let target = (cpu + 1 + (round % (online - 1))) % online;
            let _ = crate::smp::send_reschedule_ipi(target);
        }
        round += 1;
    }
    if !ok {
        SMP_TLB_MULTI_FAILURES.fetch_add(1, Ordering::AcqRel);
    }
    SMP_TLB_MULTI_DONE.fetch_add(1, Ordering::AcqRel);
}

#[cfg(feature = "smp-tlb-multi-smoke")]
extern "C" fn smp_tlb_multi_waiter(workers: usize) {
    while SMP_TLB_MULTI_DONE.load(Ordering::Acquire) < workers {
        core::hint::spin_loop();
    }
    let expected = SMP_TLB_MULTI_ROUNDS * workers;
    let shoots = SMP_TLB_MULTI_SHOOTS.load(Ordering::Acquire);
    let acks = SMP_TLB_MULTI_ACKS.load(Ordering::Acquire);
    let matched = SMP_TLB_MULTI_MATCHED.load(Ordering::Acquire);
    if SMP_TLB_MULTI_FAILURES.load(Ordering::Acquire) != 0
        || shoots != expected
        || acks != expected * workers
        || matched != expected * workers
    {
        crate::console::print(format_args!(
            "capax: smp tlb multi stress failed failures={} shoots={}/{} acks={} matched={}\n",
            SMP_TLB_MULTI_FAILURES.load(Ordering::Acquire),
            shoots,
            expected,
            acks,
            matched
        ));
        return;
    }
    crate::console::print(format_args!(
        "capax: smp tlb multi stress ok rounds={} cpus={} initiators={} shoots={} ipi={}\n",
        SMP_TLB_MULTI_ROUNDS,
        workers,
        workers,
        shoots,
        crate::smp::reschedule_ipi_count()
    ));
}

#[cfg(feature = "smp-tlb-multi-smoke")]
pub fn run_smp_tlb_multi_smoke() -> ! {
    crate::arch::sched_prepare();
    let online = crate::percpu::online_count();
    if online < 2 {
        panic!("smp tlb multi: requires at least two online CPUs");
    }
    if crate::arch::tlb_current_root() == 0 {
        panic!("smp tlb multi: kernel root unavailable");
    }
    let mut cpu = 0usize;
    while cpu < MAX_CPUS {
        if crate::percpu::is_online(cpu)
            && create_thread_on(
                cpu,
                ThreadKind::Kernel,
                1,
                smp_tlb_multi_initiator as usize,
                cpu,
            )
            .is_none()
        {
            panic!("smp tlb multi: failed to create initiator");
        }
        cpu += 1;
    }
    if create_thread_on(0, ThreadKind::Idle, PRIORITY_IDLE, smp_idle as usize, 0).is_none() {
        panic!("smp tlb multi: failed to create CPU0 idle thread");
    }
    if create_thread_on(
        0,
        ThreadKind::Kernel,
        2,
        smp_tlb_multi_waiter as usize,
        online,
    )
    .is_none()
    {
        panic!("smp tlb multi: failed to create waiter");
    }
    crate::console::print(format_args!("capax: smp tlb multi stress starting\n"));
    start_cpu(0)
}

/// Each online AP runs a worker pinned to its CPU; a CPU0 waiter gathers them.
#[cfg(all(
    feature = "smp-sched-smoke",
    any(
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "x86",
        target_arch = "arm"
    )
))]
pub fn run_smp_sched_smoke() -> ! {
    crate::arch::sched_prepare();
    if !crate::tlb::self_test() {
        panic!("smp-sched: cross-core TLB self-test failed");
    }
    crate::console::print(format_args!("capax: smp tlb ok\n"));
    crate::console::print(format_args!("capax: smp sched starting\n"));
    let target = crate::percpu::online_count().saturating_sub(1);
    AP_WORKER_TARGET.store(target, Ordering::Release);
    let mut created = 0usize;
    let mut cpu = 1usize;
    while cpu < MAX_CPUS {
        if crate::percpu::is_online(cpu) {
            if create_thread_on(cpu, ThreadKind::Kernel, 1, smp_ap_worker as usize, cpu).is_none() {
                panic!("smp-sched: failed to create AP worker");
            }
            created += 1;
        }
        cpu += 1;
    }
    if created != target {
        panic!("smp-sched: AP topology mismatch");
    }
    if create_thread_on(0, ThreadKind::Idle, PRIORITY_IDLE, smp_idle as usize, 0).is_none() {
        panic!("smp-sched: failed to create CPU0 idle thread");
    }
    if create_thread_on(0, ThreadKind::Kernel, 1, smp_waiter as usize, 0).is_none() {
        panic!("smp-sched: failed to create CPU0 waiter");
    }
    start_cpu(0)
}
