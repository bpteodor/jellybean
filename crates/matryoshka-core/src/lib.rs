//! Core logic of Matryoshka: VM model, QEMU argument building and host detection.
//! Everything here is GUI-free so it can be unit-tested.

pub mod arch;
pub mod error;
pub mod host;
pub mod paths;

pub use arch::Arch;
pub use error::{Error, ErrorKind, Result};
