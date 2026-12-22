//! Host detection: QEMU binaries, version, accelerators, firmware and resources.

pub mod binaries;

pub use binaries::{QemuBinaries, SearchPaths};
