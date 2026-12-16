//! Atomic object lifetime foundation for future capability/object tables.
//!
//! Capability and object representations are fixed by the M3 design (ADR-0013);
//! this module only provides the portable reference-count primitive those
//! representations can use across CPUs.

use core::sync::atomic::{AtomicUsize, Ordering};

/// Upper bound chosen so an increment can never wrap `usize`.
const MAX_REFERENCES: usize = usize::MAX / 2;

/// A reference count for a kernel object. `new` starts at one reference.
pub struct RefCount {
    count: AtomicUsize,
}

impl RefCount {
    pub const fn new() -> RefCount {
        RefCount {
            count: AtomicUsize::new(1),
        }
    }

    pub fn get(&self) -> usize {
        self.count.load(Ordering::Acquire)
    }

    /// Add a reference. Returns false if the count is zero (already released) or
    /// at the overflow bound.
    pub fn try_add(&self) -> bool {
        let mut current = self.count.load(Ordering::Relaxed);
        loop {
            if current == 0 || current >= MAX_REFERENCES {
                return false;
            }
            match self.count.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return true,
                Err(actual) => current = actual,
            }
        }
    }

    /// Drop a reference. Returns true only for the release that reaches zero.
    /// Releasing an already-zero count returns false.
    pub fn release(&self) -> bool {
        let mut current = self.count.load(Ordering::Relaxed);
        loop {
            if current == 0 {
                return false;
            }
            let next = current - 1;
            match self.count.compare_exchange_weak(
                current,
                next,
                Ordering::AcqRel,
                Ordering::Relaxed,
            ) {
                Ok(_) => return next == 0,
                Err(actual) => current = actual,
            }
        }
    }

    pub fn is_unique(&self) -> bool {
        self.get() == 1
    }
}

impl Default for RefCount {
    fn default() -> RefCount {
        RefCount::new()
    }
}

#[cfg(test)]
mod tests {
    use super::RefCount;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn refcount_roundtrip() {
        let count = RefCount::new();
        assert!(count.is_unique());
        assert!(count.try_add());
        assert_eq!(count.get(), 2);
        assert!(!count.release());
        assert!(count.is_unique());
        assert!(count.release());
        assert_eq!(count.get(), 0);
        assert!(!count.try_add());
        assert!(!count.release());
    }

    #[test]
    fn concurrent_adds_and_releases() {
        let count = Arc::new(RefCount::new());
        let mut threads = Vec::new();
        for _ in 0..4 {
            let count = Arc::clone(&count);
            threads.push(thread::spawn(move || {
                for _ in 0..1000 {
                    assert!(count.try_add());
                }
                for _ in 0..1000 {
                    assert!(!count.release());
                }
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }
        assert_eq!(count.get(), 1);
        assert!(count.is_unique());
    }
}
