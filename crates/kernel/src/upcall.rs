//! Generic controlled user upcalls.
//!
//! The kernel stores an opaque pending-bit set, an armed user vector and one
//! saved trap frame per process. It never assigns meaning to the bits. POSIX
//! signals, dispositions and masks are user-space policy (ADR-0105).

use crate::sync::IrqLock;

const MAX_PROCESSES: usize = crate::process::MAX_PROCESSES;
const SAVED_FRAME_BYTES: usize = 1024;

/// Reserved generic process-lifecycle event: a child process exited.
/// User space decides what this event means (POSIX maps it to SIGCHLD).
pub const EVENT_CHILD_EXIT: u32 = 1 << 31;

#[derive(Clone, Copy)]
struct Upcall {
    armed: bool,
    active: bool,
    entry: u64,
    link: u64,
    mask: u32,
    pending: u32,
    saved: [u8; SAVED_FRAME_BYTES],
}

const EMPTY_UPCALL: Upcall = Upcall {
    armed: false,
    active: false,
    entry: 0,
    link: 0,
    mask: 0,
    pending: 0,
    saved: [0; SAVED_FRAME_BYTES],
};

static UPCALLS: IrqLock<[Upcall; MAX_PROCESSES]> = IrqLock::new([EMPTY_UPCALL; MAX_PROCESSES]);

pub fn reset(process: usize) {
    if process >= MAX_PROCESSES {
        return;
    }
    let mut states = UPCALLS.lock();
    states[process] = EMPTY_UPCALL;
}

pub fn arm(process: usize, entry: u64, link: u64, mask: u32) -> bool {
    if process >= MAX_PROCESSES || entry == 0 || link == 0 {
        return false;
    }
    let mut states = UPCALLS.lock();
    let state = &mut states[process];
    state.armed = true;
    state.entry = entry;
    state.link = link;
    // Process lifecycle events are not maskable by signal masks.
    state.mask = mask & !EVENT_CHILD_EXIT;
    true
}

/// Set a generic lifecycle event bit. Unlike signal bits, the event only wakes
/// a process that has an armed upcall vector.
pub fn signal_event(process: usize, bits: u32) -> bool {
    if process >= MAX_PROCESSES || bits == 0 {
        return false;
    }
    let mut states = UPCALLS.lock();
    let state = &mut states[process];
    state.pending |= bits;
    state.armed && state.pending & !state.mask != 0
}

/// Set pending bits for a target process. Returns true when the pending set
/// contains a deliverable bit outside the current mask; the caller may then
/// wake a blocked target thread.
pub fn signal(process: usize, bits: u32) -> bool {
    if process >= MAX_PROCESSES || bits == 0 {
        return false;
    }
    let mut states = UPCALLS.lock();
    let state = &mut states[process];
    state.pending |= bits;
    state.pending & !state.mask != 0
}

/// Deliver a pending upcall on a selected thread's trap frame. The caller
/// holds the scheduler lock but no upcall lock. Returns false when nothing was
/// delivered.
pub fn deliver(process: usize, context: usize) -> bool {
    if process >= MAX_PROCESSES || context == 0 {
        return false;
    }
    let mut states = UPCALLS.lock();
    let state = &mut states[process];
    if !state.armed || state.active {
        return false;
    }
    let bits = state.pending & !state.mask;
    if bits == 0 {
        return false;
    }
    if !crate::arch::upcall_save(context, &mut state.saved) {
        return false;
    }
    if !crate::arch::upcall_install(context, state.entry, state.link, bits as u64) {
        return false;
    }
    state.pending &= !bits;
    state.active = true;
    true
}

/// Restore the frame saved by the active upcall from the user return stub.
pub fn return_current(context: usize) -> bool {
    let process = match crate::sched::current_process() {
        Some(process) => process,
        None => return false,
    };
    if process >= MAX_PROCESSES {
        return false;
    }
    let mut states = UPCALLS.lock();
    let state = &mut states[process];
    if !state.active {
        return false;
    }
    if !crate::arch::upcall_restore(context, &state.saved) {
        return false;
    }
    state.active = false;
    true
}
