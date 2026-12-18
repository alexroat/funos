//! Kernel synchronization helpers.
//!
//! The portable spinlock lives in `capax-kernel-core`. This wrapper adds the
//! local interrupt-state discipline required by any kernel lock that can be
//! taken from a thread and from an interrupt handler on the same CPU.

use core::ops::{Deref, DerefMut};

use capax_kernel_core::sync::{SpinLock, SpinLockGuard};

pub struct IrqLock<T> {
    lock: SpinLock<T>,
}

// SAFETY: the spinlock serializes access and IRQ masking prevents same-CPU
// handler re-entry while the guard is live. `T: Send` is the cross-CPU contract.
unsafe impl<T: Send> Sync for IrqLock<T> {}

impl<T> IrqLock<T> {
    pub const fn new(value: T) -> IrqLock<T> {
        IrqLock {
            lock: SpinLock::new(value),
        }
    }

    pub fn lock(&self) -> IrqLockGuard<'_, T> {
        let flags = crate::arch::interrupts_disable();
        let guard = self.lock.lock();
        IrqLockGuard {
            guard: Some(guard),
            flags,
        }
    }
}

pub struct IrqLockGuard<'a, T> {
    guard: Option<SpinLockGuard<'a, T>>,
    flags: usize,
}

impl<T> Deref for IrqLockGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        match &self.guard {
            Some(guard) => guard,
            None => unreachable!(),
        }
    }
}

impl<T> DerefMut for IrqLockGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        match &mut self.guard {
            Some(guard) => guard,
            None => unreachable!(),
        }
    }
}

impl<T> Drop for IrqLockGuard<'_, T> {
    fn drop(&mut self) {
        // Release the spinlock first, then restore the caller's interrupt state.
        if let Some(guard) = self.guard.take() {
            drop(guard);
        }
        crate::arch::interrupts_restore(self.flags);
    }
}
