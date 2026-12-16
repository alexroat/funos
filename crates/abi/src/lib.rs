//! Architecture-independent funos ABI types.
//!
//! M1 only defines the normalized boot information. Syscall numbers, handles,
//! and IPC message definitions are added with the kernel syscall interface.
#![no_std]
#![forbid(unsafe_code)]

pub mod bootinfo;

pub use bootinfo::*;
