//! Portable, host-testable kernel logic.
//!
//! Architecture code and privileged hardware access stay in `crates/kernel`.
//! Pure algorithms and synchronization primitives live here so they can be
//! tested on the host before they are used at boot.
#![cfg_attr(not(test), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod alloc;
pub mod cap;
pub mod elf;
pub mod initrd;
pub mod ipc;
pub mod object;
pub mod process;
pub mod runqueue;
pub mod sched;
pub mod smp;
pub mod smp_sched;
pub mod sync;
pub mod thread;
pub mod wait;
