//! The error type shared by the core crate and every IPC command.
//!
//! Over IPC an [`Error`] serializes to `{ "kind": "...", "message": "..." }` so the UI can
//! branch on `kind` and show `message` to the user.

use serde::{Serialize, Serializer};
use specta::Type;

/// Result alias using [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Every error Jellybean reports.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A VM, file or binary that should exist does not.
    #[error("{0}")]
    NotFound(String),
    /// A VM configuration or user input is not valid.
    #[error("{0}")]
    InvalidConfig(String),
    /// QEMU (or `qemu-img`) failed or returned something unexpected.
    #[error("{0}")]
    Qemu(String),
    /// A file-system or process I/O error.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// The action is not allowed right now, e.g. the VM is running.
    #[error("{0}")]
    Busy(String),
}

impl From<jellybean_qmp::QmpError> for Error {
    fn from(e: jellybean_qmp::QmpError) -> Self {
        Error::Qemu(e.to_string())
    }
}

/// The category of an [`Error`], as seen by the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub enum ErrorKind {
    NotFound,
    InvalidConfig,
    Qemu,
    Io,
    Busy,
}

/// The wire form of an [`Error`]: `{ kind, message }`.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename = "AppError")]
pub struct ErrorPayload {
    pub kind: ErrorKind,
    pub message: String,
}

impl Error {
    /// The category of this error.
    pub fn kind(&self) -> ErrorKind {
        match self {
            Error::NotFound(_) => ErrorKind::NotFound,
            Error::InvalidConfig(_) => ErrorKind::InvalidConfig,
            Error::Qemu(_) => ErrorKind::Qemu,
            Error::Io(_) => ErrorKind::Io,
            Error::Busy(_) => ErrorKind::Busy,
        }
    }

    /// The `{ kind, message }` value sent to the UI.
    pub fn payload(&self) -> ErrorPayload {
        ErrorPayload {
            kind: self.kind(),
            message: self.to_string(),
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        self.payload().serialize(serializer)
    }
}

impl Type for Error {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        ErrorPayload::definition(types)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_to_kind_and_message() {
        let cases = [
            (Error::NotFound("VM \"x\" not found".into()), "NotFound"),
            (Error::InvalidConfig("bad".into()), "InvalidConfig"),
            (Error::Qemu("qemu failed".into()), "Qemu"),
            (Error::Busy("VM is running".into()), "Busy"),
        ];
        for (err, kind) in cases {
            let msg = err.to_string();
            assert_eq!(
                serde_json::to_value(&err).unwrap(),
                json!({ "kind": kind, "message": msg })
            );
        }
    }

    #[test]
    fn io_errors_convert_and_keep_their_message() {
        let io = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
        let err: Error = io.into();
        assert_eq!(err.kind(), ErrorKind::Io);
        assert_eq!(
            serde_json::to_value(&err).unwrap(),
            json!({ "kind": "Io", "message": "denied" })
        );
    }
}
