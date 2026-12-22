//! Disk images, through `qemu-img` (argument vectors only).

use std::path::{Path, PathBuf};

use crate::host::run::run_capture;
use crate::{Error, Result};

const GIB: u64 = 1024 * 1024 * 1024;

/// A `qemu-img` binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QemuImg {
    bin: PathBuf,
}

impl QemuImg {
    pub fn new(bin: impl Into<PathBuf>) -> QemuImg {
        QemuImg { bin: bin.into() }
    }

    /// Creates an empty, thin-provisioned qcow2 image of `size_gib` GiB.
    /// Refuses to overwrite an existing file (`qemu-img` itself would).
    pub fn create_qcow2(&self, path: &Path, size_gib: u32) -> Result<()> {
        if size_gib == 0 {
            return Err(Error::InvalidConfig(
                "A disk must be at least 1 GiB.".into(),
            ));
        }
        if path.exists() {
            return Err(Error::InvalidConfig(format!(
                "{} already exists.",
                path.display()
            )));
        }
        let size = (u64::from(size_gib) * GIB).to_string();
        run_capture(
            &self.bin,
            &[
                "create".as_ref(),
                "-q".as_ref(),
                "-f".as_ref(),
                "qcow2".as_ref(),
                path.as_os_str(),
                size.as_ref(),
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::host::{QemuBinaries, SearchPaths};

    /// The real `qemu-img`, or `None` (and a note) when QEMU isn't installed.
    pub(crate) fn real_qemu_img() -> Option<QemuImg> {
        let bins = QemuBinaries::find(&SearchPaths::from_env(None, None));
        if bins.img.is_none() {
            eprintln!("qemu-img not found: skipping integration test");
        }
        bins.img.map(QemuImg::new)
    }

    #[test]
    fn create_rejects_zero_size_and_existing_files() {
        let img = QemuImg::new("/nonexistent/qemu-img");
        let tmp = tempfile::tempdir().unwrap();
        assert!(img.create_qcow2(&tmp.path().join("a.qcow2"), 0).is_err());
        let existing = tmp.path().join("b.qcow2");
        std::fs::write(&existing, "keep").unwrap();
        let e = img.create_qcow2(&existing, 1).unwrap_err();
        assert!(e.to_string().contains("already exists"), "{e}");
        assert_eq!(std::fs::read_to_string(existing).unwrap(), "keep");
    }

    #[test]
    fn create_qcow2_with_real_qemu_img() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("disk0.qcow2");
        img.create_qcow2(&path, 2).unwrap();
        let head = std::fs::read(&path).unwrap();
        assert_eq!(&head[..4], b"QFI\xfb", "qcow2 magic");
        // Thin: far smaller than 2 GiB on disk.
        assert!(std::fs::metadata(&path).unwrap().len() < 10 * 1024 * 1024);
    }
}
