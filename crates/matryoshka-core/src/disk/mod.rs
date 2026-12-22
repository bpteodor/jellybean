//! Disk images, through `qemu-img` (argument vectors only).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::host::run::run_capture;
use crate::{Error, Result};

const GIB: u64 = 1024 * 1024 * 1024;

/// What `qemu-img info` says about an image. Sizes are in bytes.
///
/// Byte counts are `u64` in Rust and `number` in TypeScript: exact up to 8 PiB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DiskInfo {
    /// `qcow2`, `raw`, `vmdk`, `vdi`, …
    pub format: String,
    /// Size the guest sees.
    #[serde(rename = "virtual-size")]
    #[specta(type = f64)]
    pub virtual_size: u64,
    /// Space used on the host (absent for some formats and file systems).
    #[serde(rename = "actual-size", default)]
    #[specta(type = Option<f64>)]
    pub actual_size: Option<u64>,
    /// The backing file as written in the image, if it has one.
    #[serde(rename = "backing-filename", default)]
    pub backing_file: Option<String>,
}

/// Parses `qemu-img info --output=json` output.
pub fn parse_info(json: &str) -> Result<DiskInfo> {
    serde_json::from_str(json)
        .map_err(|e| Error::Qemu(format!("Unexpected qemu-img info output: {e}")))
}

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

    /// Reads format and sizes of an image. Uses `-U` (force-share) so it also
    /// works while a VM has the image open.
    pub fn info(&self, path: &Path) -> Result<DiskInfo> {
        let out = run_capture(
            &self.bin,
            &[
                "info".as_ref(),
                "-U".as_ref(),
                "--output=json".as_ref(),
                path.as_os_str(),
            ],
        )?;
        parse_info(&out)
    }

    /// Grows an image to `new_size` bytes. Shrinking is refused (it would cut off
    /// guest data); the same size is a no-op. The caller makes sure the VM is stopped.
    pub fn resize(&self, path: &Path, new_size: u64) -> Result<()> {
        let info = self.info(path)?;
        if new_size < info.virtual_size {
            return Err(Error::InvalidConfig(format!(
                "Disks can only grow: {} is smaller than the current {}.",
                format_size(new_size),
                format_size(info.virtual_size)
            )));
        }
        if new_size == info.virtual_size {
            return Ok(());
        }
        let size = new_size.to_string();
        run_capture(
            &self.bin,
            &[
                "resize".as_ref(),
                "-q".as_ref(),
                "-f".as_ref(),
                info.format.as_ref(),
                path.as_os_str(),
                size.as_ref(),
            ],
        )?;
        Ok(())
    }
}

/// `3 GiB`, `1.5 GiB`, `512 MiB`.
pub fn format_size(bytes: u64) -> String {
    const MIB: u64 = 1024 * 1024;
    if bytes >= GIB {
        let g = bytes as f64 / GIB as f64;
        if bytes.is_multiple_of(GIB) {
            format!("{g:.0} GiB")
        } else {
            format!("{g:.1} GiB")
        }
    } else {
        format!("{} MiB", bytes.div_ceil(MIB))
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

    const INFO_QCOW2: &str = r#"{
        "children": [{"name": "file", "info": {"virtual-size": 197120, "format": "file"}}],
        "virtual-size": 1073741824,
        "filename": "/tmp/o.qcow2",
        "cluster-size": 65536,
        "format": "qcow2",
        "actual-size": 200704,
        "backing-filename-format": "qcow2",
        "full-backing-filename": "/tmp/t.qcow2",
        "backing-filename": "t.qcow2",
        "dirty-flag": false
    }"#;

    #[test]
    fn parses_info_json() {
        let i = parse_info(INFO_QCOW2).unwrap();
        assert_eq!(i.format, "qcow2");
        assert_eq!(i.virtual_size, 1 << 30);
        assert_eq!(i.actual_size, Some(200704));
        assert_eq!(i.backing_file.as_deref(), Some("t.qcow2"));
    }

    #[test]
    fn parses_info_without_optional_fields() {
        let i = parse_info(r#"{"format":"raw","virtual-size":512}"#).unwrap();
        assert_eq!((i.actual_size, i.backing_file), (None, None));
        assert!(parse_info("not json").is_err());
    }

    #[test]
    fn info_with_real_qemu_img() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("d.qcow2");
        img.create_qcow2(&path, 3).unwrap();
        let i = img.info(&path).unwrap();
        assert_eq!(i.format, "qcow2");
        assert_eq!(i.virtual_size, 3 * GIB);
        assert!(i.actual_size.is_some());
        assert_eq!(i.backing_file, None);
        assert!(img.info(&tmp.path().join("missing.qcow2")).is_err());
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(format_size(3 * GIB), "3 GiB");
        assert_eq!(format_size(3 * GIB / 2), "1.5 GiB");
        assert_eq!(format_size(512 * 1024 * 1024), "512 MiB");
    }

    #[test]
    fn resize_grows_and_refuses_to_shrink() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("r.qcow2");
        img.create_qcow2(&path, 2).unwrap();
        img.resize(&path, 5 * GIB).unwrap();
        assert_eq!(img.info(&path).unwrap().virtual_size, 5 * GIB);
        img.resize(&path, 5 * GIB).unwrap();
        let e = img.resize(&path, GIB).unwrap_err();
        assert!(e.to_string().contains("only grow"), "{e}");
        assert_eq!(img.info(&path).unwrap().virtual_size, 5 * GIB);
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
