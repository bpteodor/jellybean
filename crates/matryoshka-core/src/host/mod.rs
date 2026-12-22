//! Host detection: QEMU binaries, version, accelerators, firmware and resources.

pub mod binaries;
mod run;
pub mod version;

pub use binaries::{QemuBinaries, SearchPaths};
pub use version::{QemuVersion, MIN_QEMU_VERSION};
