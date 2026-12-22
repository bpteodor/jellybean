//! Host detection: QEMU binaries, version, accelerators, firmware and resources.

pub mod accel;
pub mod binaries;
pub mod firmware;
pub mod resources;
mod run;
pub mod version;

pub use accel::Accel;
pub use binaries::{QemuBinaries, SearchPaths};
pub use firmware::{FirmwareInfo, FirmwareRole};
pub use resources::HostResources;
pub use version::{QemuVersion, MIN_QEMU_VERSION};
