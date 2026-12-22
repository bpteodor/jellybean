//! Running VMs: spawning QEMU, tracking its state and log files.

pub mod lock;
pub mod logs;
pub mod serial;
pub mod state;
pub mod supervisor;

pub use serial::{SerialChunk, SerialTail};
pub use state::VmState;
pub use supervisor::{
    LaunchSpec, ShutdownOutcome, Started, Supervisor, VmStateEvent, KILL_GRACE, SHUTDOWN_TIMEOUT,
};
