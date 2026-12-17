//! Kernel thread lifecycle and scheduler entry points.
//!
//! The policy engine is `funos_kernel_core::sched`. This module supplies the
//! kernel-side stacks, trap contexts, thread startup/exit, and the timer
//! preemption hook. It is feature-gated while the scheduler is being brought
//! up on each target.

use core::sync::atomic::{AtomicBool, Ordering};

use funos_kernel_core::alloc::PAGE_SIZE;
#[cfg(feature = "task-smoke")]
use funos_kernel_core::sched::NO_PROCESS;
use funos_kernel_core::sched::{SchedulerN, ThreadId, ThreadKind, ThreadResources, PRIORITY_IDLE};

use crate::sync::IrqLock;

const THREAD_STACK_PAGES: usize = 4;
const KERNEL_THREADS: usize = 64;
type KernelScheduler = SchedulerN<KERNEL_THREADS>;

static SCHEDULER: IrqLock<KernelScheduler> = IrqLock::new(SchedulerN::new());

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
    if resources.address_space() != 0 {
        crate::arch::destroy_user_address_space(resources.address_space());
    }
}

#[cfg(feature = "task-smoke")]
fn activate(scheduler: &KernelScheduler, id: ThreadId) {
    if let Some(stack_top) = scheduler.stack_top(id) {
        let address_space = scheduler.address_space(id).unwrap_or(0);
        crate::arch::sched_activate(address_space, stack_top);
    }
}
static WORKER_ONE_STARTED: AtomicBool = AtomicBool::new(false);
static WORKER_TWO_RAN: AtomicBool = AtomicBool::new(false);

/// Allocate a kernel stack, let the architecture build the initial trap frame,
/// and publish the thread into the ready queue.
pub fn create_thread(kind: ThreadKind, priority: u8, entry: usize, arg: usize) -> Option<ThreadId> {
    let id = {
        let mut scheduler = SCHEDULER.lock();
        scheduler.reserve(priority, kind)?
    };
    let stack = match crate::memory::alloc_zeroed_pages(THREAD_STACK_PAGES) {
        Some(stack) => stack,
        None => {
            SCHEDULER.lock().mark_dead(id);
            return None;
        }
    };
    let stack_top = stack + (THREAD_STACK_PAGES * PAGE_SIZE) as u64;
    let context = match crate::arch::sched_build_context(id.raw() as usize, entry, arg, stack_top) {
        Some(context) => context,
        None => {
            SCHEDULER.lock().mark_dead(id);
            return None;
        }
    };
    let mut scheduler = SCHEDULER.lock();
    if !scheduler.publish(id, context, stack_top, entry, arg, 0) {
        scheduler.mark_dead(id);
        return None;
    }
    if kind == ThreadKind::Idle && !scheduler.set_idle(id) {
        scheduler.mark_dead(id);
        return None;
    }
    Some(id)
}

/// Create a user thread bound to an existing process. The caller owns the
/// process slot until this succeeds; failures leave the process slot for the
/// caller to destroy.
#[cfg(feature = "task-smoke")]
pub fn create_user_thread_for_process(
    priority: u8,
    process: usize,
    address_space: usize,
    user_entry: u64,
    user_stack: u64,
) -> Option<ThreadId> {
    let id = {
        let mut scheduler = SCHEDULER.lock();
        scheduler.reserve(priority, ThreadKind::User)?
    };
    let stack = match crate::memory::alloc_zeroed_pages(THREAD_STACK_PAGES) {
        Some(stack) => stack,
        None => {
            SCHEDULER.lock().mark_dead(id);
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
            SCHEDULER.lock().mark_dead(id);
            return None;
        }
    };
    let mut scheduler = SCHEDULER.lock();
    if !scheduler.set_process(id, process) {
        scheduler.mark_dead(id);
        return None;
    }
    if !scheduler.publish(
        id,
        context,
        stack_top,
        user_entry as usize,
        0,
        address_space,
    ) {
        scheduler.mark_dead(id);
        return None;
    }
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
    let scheduler = SCHEDULER.lock();
    let current = scheduler.current()?;
    scheduler.address_space(current)
}

/// Install a new private address-space root on the current thread. Exec uses
/// this before switching CR3/TTBR0 so the scheduler's next activation agrees
/// with the active root.
#[cfg(feature = "task-smoke")]
pub fn set_current_address_space(address_space: usize) -> bool {
    let mut scheduler = SCHEDULER.lock();
    let current = match scheduler.current() {
        Some(id) => id,
        None => return false,
    };
    scheduler.set_address_space(current, address_space)
}

/// Return the currently running thread id.
#[cfg(feature = "task-smoke")]
pub fn current_thread() -> Option<ThreadId> {
    SCHEDULER.lock().current()
}

/// Wake a blocked thread by id. Kernel object paths call this while holding
/// their object lock; M3 is single-core and IRQ-disabled in syscall paths.
#[cfg(feature = "task-smoke")]
pub fn wake_thread(id: ThreadId) -> bool {
    SCHEDULER.lock().wake(id)
}

/// Block the current thread and switch to the next runnable frame. The caller
/// holds no scheduler lock; the current trap frame remains the blocked
/// thread's saved context.
#[cfg(feature = "task-smoke")]
pub fn block_current(context: usize) -> usize {
    let mut scheduler = SCHEDULER.lock();
    let next = match scheduler.block_current_and_switch(context) {
        Some(id) => id,
        None => crate::arch::halt_forever(),
    };
    activate(&scheduler, next);
    match scheduler.context(next) {
        Some(context) => context,
        None => crate::arch::halt_forever(),
    }
}

/// Return the process bound to the currently running thread, if any.
#[cfg(feature = "task-smoke")]
pub fn current_process() -> Option<usize> {
    let scheduler = SCHEDULER.lock();
    let current = scheduler.current()?;
    let process = scheduler.process(current)?;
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
    crate::console::print(format_args!("funos: task idle ticks={}\n", ticks()));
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
    crate::console::print(format_args!("funos: timer worker\n"));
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
    let mut scheduler = SCHEDULER.lock();
    scheduler.exit_current();
    let next = match scheduler.preempt(context) {
        Some(id) => id,
        None => crate::arch::halt_forever(),
    };
    #[cfg(feature = "task-smoke")]
    activate(&scheduler, next);
    match scheduler.context(next) {
        Some(context) => context,
        None => crate::arch::halt_forever(),
    }
}

/// Rust entry called by the architecture's first-time thread trampoline.
/// The architecture passes the thread id in its first argument register.
#[no_mangle]
pub extern "C" fn funos_thread_start(id: usize) -> ! {
    start_thread(ThreadId::from_raw(id as u32))
}

/// First-time trampoline for architectures that do not pass the thread id in a
/// register (for example i386 cdecl). The scheduler's current thread is the
/// one that was just switched in.
#[no_mangle]
pub extern "C" fn funos_thread_start_current() -> ! {
    let id = {
        let scheduler = SCHEDULER.lock();
        match scheduler.current() {
            Some(id) => id,
            None => crate::arch::halt_forever(),
        }
    };
    start_thread(id)
}

fn start_thread(id: ThreadId) -> ! {
    let (entry, arg) = {
        let scheduler = SCHEDULER.lock();
        match (scheduler.entry(id), scheduler.arg(id)) {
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
        let mut scheduler = SCHEDULER.lock();
        scheduler.exit_current();
    }
    loop {
        crate::arch::sched_wait_for_interrupt();
    }
}

/// Timer preemption hook. `context` is the address of the current thread's
/// saved trap frame. Returns the trap-frame address of the next thread.
pub fn on_timer(context: usize) -> usize {
    let (next_context, released) = {
        let mut scheduler = SCHEDULER.lock();
        let released = scheduler.reclaim_one_dead();
        scheduler.tick();
        #[cfg(feature = "task-tlb-smoke")]
        if let Some(current) = scheduler.current() {
            if let Some(root) = scheduler.address_space(current) {
                crate::tlb_test::after_tick(root);
            }
        }
        let next = match scheduler.preempt(context) {
            Some(id) => id,
            None => crate::arch::halt_forever(),
        };
        #[cfg(feature = "task-smoke")]
        activate(&scheduler, next);
        let next_context = match scheduler.context(next) {
            Some(context) => context,
            None => crate::arch::halt_forever(),
        };
        (next_context, released)
    };
    if let Some(resources) = released {
        release_thread_resources(resources);
    }
    next_context
}

pub fn ticks() -> u64 {
    SCHEDULER.lock().ticks()
}

/// Enter the scheduler from the boot stack. Never returns.
pub fn start() -> ! {
    let context = {
        let mut scheduler = SCHEDULER.lock();
        let next = match scheduler.start() {
            Some(id) => id,
            None => crate::arch::halt_forever(),
        };
        #[cfg(feature = "task-smoke")]
        activate(&scheduler, next);
        match scheduler.context(next) {
            Some(context) => context,
            None => crate::arch::halt_forever(),
        }
    };
    crate::arch::sched_start_context(context)
}

extern "C" fn worker_one(_arg: usize) {
    WORKER_ONE_STARTED.store(true, Ordering::Release);
    while !WORKER_TWO_RAN.load(Ordering::Acquire) {
        core::hint::spin_loop();
    }
    crate::console::print(format_args!("funos: sched preempt ok\n"));
}

extern "C" fn worker_two(_arg: usize) {
    while !WORKER_ONE_STARTED.load(Ordering::Acquire) {
        core::hint::spin_loop();
    }
    crate::console::print(format_args!("funos: sched worker=2\n"));
    WORKER_TWO_RAN.store(true, Ordering::Release);
}

extern "C" fn idle_thread(_arg: usize) {
    crate::console::print(format_args!("funos: sched idle ticks={}\n", ticks()));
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
    crate::console::print(format_args!("funos: sched starting\n"));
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
