//! Disks and optical drives.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;

/// What a drive is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DriveKind {
    Disk,
    Cdrom,
}

/// How the drive is attached to the guest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum DriveInterface {
    Virtio,
    Nvme,
    Sata,
    Usb,
    /// Legacy IDE on the `pc` machine's built-in controller (x86 only), for old
    /// systems without AHCI drivers, such as DOS.
    Ide,
}

/// One `[[drives]]` entry of `vm.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Drive {
    /// Unique within the VM, e.g. `disk0` or `cd0`. Also used as the QEMU node name.
    pub id: String,
    pub kind: DriveKind,
    pub interface: DriveInterface,
    /// The image. Relative paths are relative to the bundle folder (`disks/disk0.qcow2`);
    /// files outside the bundle (an ISO in Downloads) stay absolute. `None` = empty drive.
    #[serde(default)]
    pub path: Option<PathBuf>,
    #[serde(default)]
    pub read_only: bool,
    /// Media can be changed while the VM runs (CD-ROMs, USB sticks).
    #[serde(default)]
    pub removable: bool,
}

impl Drive {
    /// A new disk image stored in the bundle at `disks/<id>.qcow2`.
    pub fn new_disk(id: impl Into<String>, interface: DriveInterface) -> Drive {
        let id = id.into();
        Drive {
            path: Some(PathBuf::from("disks").join(format!("{id}.qcow2"))),
            id,
            kind: DriveKind::Disk,
            interface,
            read_only: false,
            removable: false,
        }
    }

    /// An empty, removable CD-ROM drive.
    pub fn new_cdrom(id: impl Into<String>, interface: DriveInterface) -> Drive {
        Drive {
            id: id.into(),
            kind: DriveKind::Cdrom,
            interface,
            path: None,
            read_only: true,
            removable: true,
        }
    }

    /// The absolute path of the image, given the bundle folder.
    pub fn resolve(&self, bundle_dir: &Path) -> Option<PathBuf> {
        self.path.as_ref().map(|p| bundle_dir.join(p))
    }
}

/// The form a path is stored in: relative when it lies inside `bundle_dir`, else unchanged.
pub fn to_stored_path(bundle_dir: &Path, path: &Path) -> PathBuf {
    match path.strip_prefix(bundle_dir) {
        Ok(rel) if path.is_absolute() => rel.to_path_buf(),
        _ => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_disk_lives_in_bundle_disks_dir() {
        let d = Drive::new_disk("disk0", DriveInterface::Virtio);
        assert_eq!(d.path.as_deref(), Some(Path::new("disks/disk0.qcow2")));
        assert_eq!(
            d.resolve(Path::new("/lib/A.jellybean")),
            Some(PathBuf::from("/lib/A.jellybean/disks/disk0.qcow2"))
        );
    }

    #[test]
    fn absolute_paths_resolve_unchanged() {
        let mut cd = Drive::new_cdrom("cd0", DriveInterface::Usb);
        assert_eq!(cd.resolve(Path::new("/b")), None);
        cd.path = Some("/Users/me/Downloads/debian.iso".into());
        assert_eq!(
            cd.resolve(Path::new("/b")),
            Some(PathBuf::from("/Users/me/Downloads/debian.iso"))
        );
    }

    #[test]
    fn stored_path_is_relative_only_inside_bundle() {
        let b = Path::new("/lib/A.jellybean");
        assert_eq!(
            to_stored_path(b, Path::new("/lib/A.jellybean/disks/x.qcow2")),
            PathBuf::from("disks/x.qcow2")
        );
        assert_eq!(
            to_stored_path(b, Path::new("/tmp/x.iso")),
            PathBuf::from("/tmp/x.iso")
        );
    }

    #[test]
    fn missing_flags_default_to_false() {
        let d: Drive =
            serde_json::from_str(r#"{"id":"cd0","kind":"cdrom","interface":"sata"}"#).unwrap();
        assert_eq!(d.path, None);
        assert!(!d.read_only && !d.removable);
    }
}
