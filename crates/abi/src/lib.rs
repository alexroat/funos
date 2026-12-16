//! Architecture-independent funos ABI types.
//!
//! The crate currently defines normalized boot information plus the M2.3
//! user virtual-layout and initial syscall numbers. Handles and IPC message
//! definitions are added with the kernel service interface.
#![no_std]
#![forbid(unsafe_code)]

pub mod bootinfo;
pub mod syscall;
pub mod user;

pub use bootinfo::*;
pub use syscall::*;
pub use user::*;
