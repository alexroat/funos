//! Monotonic timer sleep queue.
//!
//! This is a mechanism, not POSIX timer policy: the kernel only remembers an
//! absolute tick deadline for a blocked user thread and wakes it on the 100 Hz
//! timer path. `SYSCALL_SLEEP_UNTIL` registers the current thread and returns
//! the normal blocking sentinel; the trap handler then blocks it. The user
//! runtime retries the syscall if it observes `WouldBlock`, which also makes
//! cross-CPU wake races harmless: an entry is removed only after the thread is
//! observed blocked and has been successfully woken.

use capax_kernel_core::sched::{ThreadId, ThreadState};

use crate::sync::IrqLock;

const MAX_SLEEPERS: usize = 32;

#[derive(Clone, Copy)]
struct Sleeper {
    id: ThreadId,
    deadline: u64,
}

const EMPTY_SLEEPER: Sleeper = Sleeper {
    id: ThreadId::INVALID,
    deadline: 0,
};

static SLEEPERS: IrqLock<[Sleeper; MAX_SLEEPERS]> = IrqLock::new([EMPTY_SLEEPER; MAX_SLEEPERS]);

/// Register the current thread to be woken at an absolute monotonic tick.
/// Returns false when the fixed sleep queue is full.
pub fn register(id: ThreadId, deadline: u64) -> bool {
    if !id.is_valid() {
        return false;
    }
    let mut sleepers = SLEEPERS.lock();
    let mut index = 0usize;
    while index < MAX_SLEEPERS {
        let entry = sleepers[index];
        if entry.id == id {
            sleepers[index].deadline = deadline;
            return true;
        }
        if !entry.id.is_valid() {
            sleepers[index] = Sleeper { id, deadline };
            return true;
        }
        index += 1;
    }
    false
}

/// Wake threads whose deadline has passed. Entries whose thread has not yet
/// reached the blocked state are left for the next tick; dead entries are
/// reclaimed.
pub fn wake_due(now: u64) {
    let mut sleepers = SLEEPERS.lock();
    let mut index = 0usize;
    while index < MAX_SLEEPERS {
        let id = sleepers[index].id;
        if id.is_valid() && sleepers[index].deadline <= now {
            match crate::sched::thread_state(id) {
                Some(ThreadState::Blocked) => {
                    if crate::sched::wake_thread(id) {
                        sleepers[index] = EMPTY_SLEEPER;
                    }
                }
                Some(ThreadState::Dead)
                | Some(ThreadState::Unused)
                | Some(ThreadState::Reserved)
                | None => {
                    sleepers[index] = EMPTY_SLEEPER;
                }
                Some(ThreadState::Running) | Some(ThreadState::Ready) => {}
            }
        }
        index += 1;
    }
}
