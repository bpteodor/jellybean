//! QEMU version detection (`qemu-system-* --version`).

use std::fmt;
use std::path::Path;

use serde::Serialize;
use specta::Type;

use super::run::run_capture;
use crate::{Error, Result};

/// A QEMU release number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Type)]
pub struct QemuVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

/// The oldest QEMU Matryoshka supports.
pub const MIN_QEMU_VERSION: QemuVersion = QemuVersion {
    major: 8,
    minor: 2,
    patch: 0,
};

impl fmt::Display for QemuVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl QemuVersion {
    /// Parses the output of `qemu-system-* --version`, e.g.
    /// `QEMU emulator version 9.1.2 (Debian 1:9.1.2+ds-1)`.
    pub fn parse_version_output(output: &str) -> Result<QemuVersion> {
        let rest = output
            .lines()
            .find_map(|l| l.split_once("version ").map(|(_, r)| r))
            .ok_or_else(|| Error::Qemu(format!("unexpected QEMU version output: {output:?}")))?;
        let token = rest.split_whitespace().next().unwrap_or("");
        Self::parse(token)
            .ok_or_else(|| Error::Qemu(format!("cannot parse QEMU version from {token:?}")))
    }

    /// Parses `9.1.2`, `8.2` or `10.0.50` (a missing patch counts as 0).
    pub fn parse(s: &str) -> Option<QemuVersion> {
        // Drop any pre-release / build suffix such as "-rc1" or "+ds".
        let core = s.split(['-', '+']).next()?;
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = match parts.next() {
            Some(p) => p.parse().ok()?,
            None => 0,
        };
        if parts.next().is_some() {
            return None;
        }
        Some(QemuVersion {
            major,
            minor,
            patch,
        })
    }

    /// True when this version is at least [`MIN_QEMU_VERSION`].
    pub fn is_supported(self) -> bool {
        self >= MIN_QEMU_VERSION
    }

    /// Errors with [`Error::Qemu`] when the version is older than [`MIN_QEMU_VERSION`].
    pub fn check_supported(self) -> Result<()> {
        if self.is_supported() {
            Ok(())
        } else {
            Err(Error::Qemu(format!(
                "QEMU {self} is too old; Matryoshka needs {MIN_QEMU_VERSION} or later"
            )))
        }
    }
}

/// Runs `<binary> --version` and parses the result.
pub fn detect_version(binary: &Path) -> Result<QemuVersion> {
    let out = run_capture(binary, &["--version"])?;
    QemuVersion::parse_version_output(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(major: u32, minor: u32, patch: u32) -> QemuVersion {
        QemuVersion {
            major,
            minor,
            patch,
        }
    }

    #[test]
    fn parses_real_world_outputs() {
        let samples = [
            (
                "QEMU emulator version 9.1.2\nCopyright (c) 2003-2024 Fabrice Bellard and the QEMU Project developers\n",
                v(9, 1, 2),
            ),
            (
                "QEMU emulator version 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.4)\nCopyright (c) 2003-2023 Fabrice Bellard\n",
                v(8, 2, 2),
            ),
            ("QEMU emulator version 10.0.50 (v10.0.0-1234-gabcdef)\n", v(10, 0, 50)),
            ("QEMU emulator version 7.2.0\n", v(7, 2, 0)),
            ("QEMU emulator version 9.0.0-rc1\n", v(9, 0, 0)),
            ("qemu-img version 9.1.2\nCopyright ...\n", v(9, 1, 2)),
        ];
        for (out, want) in samples {
            assert_eq!(
                QemuVersion::parse_version_output(out).unwrap(),
                want,
                "{out}"
            );
        }
    }

    #[test]
    fn rejects_garbage() {
        for out in ["", "hello world", "QEMU emulator version x.y", "version 1"] {
            let err = QemuVersion::parse_version_output(out).unwrap_err();
            assert!(matches!(err, Error::Qemu(_)), "{out}");
        }
        assert_eq!(QemuVersion::parse("1.2.3.4"), None);
    }

    #[test]
    fn minimum_is_8_2() {
        assert!(v(8, 2, 0).is_supported());
        assert!(v(9, 0, 0).is_supported());
        assert!(v(10, 0, 0).is_supported());
        assert!(!v(8, 1, 5).is_supported());
        assert!(!v(7, 2, 0).is_supported());
        let err = v(8, 1, 0).check_supported().unwrap_err().to_string();
        assert!(err.contains("8.1.0") && err.contains("8.2.0"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn detects_version_by_running_the_binary() {
        let dir = tempfile::tempdir().unwrap();
        let bin = crate::host::binaries::tests::fake_exe(
            dir.path(),
            "qemu-system-aarch64",
            "echo 'QEMU emulator version 9.2.0'",
        );
        assert_eq!(detect_version(&bin).unwrap(), v(9, 2, 0));
    }
}
