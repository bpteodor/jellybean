//! Running VMs: spawning QEMU, tracking its state and log files.

pub mod logs;
pub mod supervisor;

pub use supervisor::{LaunchSpec, Started, Supervisor};
