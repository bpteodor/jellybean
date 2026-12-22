//! Core logic of Matryoshka: VM model, QEMU argument building and host detection.
//! Everything here is GUI-free so it can be unit-tested.

pub mod error;

pub use error::{Error, ErrorKind, Result};
