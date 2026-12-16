//! Kernel thread lifecycle and scheduler entry points.
//!
//! The policy engine is `funos_kernel_core::sched`. This module supplies the
//! kernel-side stacks, trap contexts, thread startup/exit, and the timer
//! preemption hook. It is feature-gated while the scheduler is being brought
//! up on each target.

use core::sync::atomic::{AtomicBool, Ordering};

use funos_kernel_core::alloc::PAGE_SIZE;
use funos_kernel_core::sched::{Scheduler, ThreadId, ThreadKind, PRIORITY_IDLE};

use crate::sync::IrqLock;

const THREAD_STACK_PAGES: usize = 4;

static SCHEDULER: IrqLock<Scheduler> = IrqLock::new(Scheduler::new());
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
    let context = match crate::arch::sched_build_context(id.index(), entry, arg, stack_top) {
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

/// Rust entry called by the architecture's first-time thread trampoline.
/// The architecture passes the thread id in its first argument register.
#[no_mangle]
pub extern "C" fn funos_thread_start(id: usize) -> ! {
    start_thread(ThreadId(id as u16))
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
    let mut scheduler = SCHEDULER.lock();
    scheduler.tick();
    let next = match scheduler.preempt(context) {
        Some(id) => id,
        None => crate::arch::halt_forever(),
    };
    match scheduler.context(next) {
        Some(context) => context,
        None => crate::arch::halt_forever(),
    }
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
