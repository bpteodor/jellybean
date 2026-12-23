//! Running VMs: spawning QEMU, tracking its state and log files.

pub mod lock;
pub mod logs;
pub mod media;
pub mod ports;
pub mod serial;
pub mod state;
pub mod stats;
pub mod supervisor;
pub mod tpm;

pub use media::MediaState;
pub use ports::{ConsoleAccess, ConsolePorts};
pub use serial::{SerialChunk, SerialTail};
pub use state::VmState;
pub use stats::{VmSample, STATS_INTERVAL};
pub use supervisor::{
    LaunchSpec, ShutdownOutcome, Started, Supervisor, VmMediaEvent, VmStateEvent, KILL_GRACE,
    SHUTDOWN_TIMEOUT, THUMB_FILE, THUMB_INTERVAL,
};
