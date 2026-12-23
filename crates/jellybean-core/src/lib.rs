//! Core logic of Jellybean: VM model, QEMU argument building and host detection.
//! Everything here is GUI-free so it can be unit-tested.

pub mod arch;
pub mod config;
pub mod diagnostics;
pub mod disk;
pub mod error;
pub mod host;
pub mod library;
pub mod paths;
pub mod prefs;
pub mod qemu;
pub mod runner;
pub mod snapshot;

pub use arch::Arch;
pub use config::{OsKind, VmConfig, SCHEMA_VERSION};
pub use disk::{format_size, parse_progress, DiskInfo, ImageSnapshot, QemuImg, SnapshotOp};
pub use error::{Error, ErrorKind, Result};
pub use library::Library;
