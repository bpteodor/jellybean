//! Running VMs: spawning QEMU, tracking its state and log files.

pub mod lock;
pub mod logs;
pub mod state;
pub mod supervisor;

pub use state::VmState;
pub use supervisor::{LaunchSpec, Started, Supervisor, VmStateEvent};
