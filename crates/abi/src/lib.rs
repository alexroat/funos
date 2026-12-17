//! Architecture-independent funos ABI types.
//!
//! The crate defines normalized boot information, the M2 user virtual-layout
//! and syscall scaffolding, and the native M3 handle/rights/error ABI. IPC
//! message definitions are added with the endpoint implementation.
#![no_std]
#![forbid(unsafe_code)]

pub mod bootinfo;
pub mod error;
pub mod handle;
pub mod ipc;
pub mod syscall;
pub mod user;

pub use bootinfo::*;
pub use error::*;
pub use handle::*;
pub use ipc::*;
pub use syscall::*;
pub use user::*;
