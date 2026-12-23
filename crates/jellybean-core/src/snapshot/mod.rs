//! Snapshots of a whole VM (disks plus, when it runs, memory and device state), stored
//! inside its qcow2 images by QEMU's `snapshot-save`.

pub mod list;
pub mod ops;

pub use list::{list_offline, VmSnapshot};

pub use ops::{
    check_name, delete_offline, restore_offline, take_offline, take_pending_loadvm, LOADVM_FILE,
};

use serde::Serialize;
use specta::Type;

use crate::config::{DriveKind, Firmware};
use crate::qemu::image_format;
use crate::VmConfig;

/// Whether the VM can take snapshots, and why not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct SnapshotEligibility {
    pub allowed: bool,
    /// Why snapshots are off, for the UI (empty when allowed).
    pub reasons: Vec<String>,
    /// Things that may make a snapshot of the *running* VM fail (it still works while
    /// stopped).
    pub warnings: Vec<String>,
    /// The drives the snapshot covers (every writable image, plus `efi-vars` on UEFI).
    pub drives: Vec<String>,
    /// The disk QEMU stores the memory state in: the first writable disk.
    pub vmstate: Option<String>,
}

/// The pseudo drive id of a UEFI VM's variable store (`efi/vars.qcow2`, always qcow2).
pub const EFI_VARS_DRIVE: &str = "efi-vars";

/// Snapshots need every writable drive to be qcow2 (QEMU keeps snapshots inside the
/// images; a raw image would be left behind on restore) and at least one writable disk
/// to hold the memory state. CD-ROMs and read-only disks don't count. UEFI variables are
/// qcow2 by construction.
pub fn eligibility(vm: &VmConfig) -> SnapshotEligibility {
    let mut reasons = Vec::new();
    let mut drives = Vec::new();
    let writable = vm
        .drives
        .iter()
        .filter(|d| d.kind == DriveKind::Disk && !d.read_only)
        .filter_map(|d| d.path.as_ref().map(|p| (d, p)));
    for (d, path) in writable {
        if image_format(path) == "qcow2" {
            drives.push(d.id.clone());
        } else {
            let file = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| d.id.clone());
            reasons.push(format!(
                "Disk \"{}\" ({file}) is a raw image. Snapshots need qcow2 disks: convert it \
                 with `qemu-img convert -O qcow2`, or mark it read-only.",
                d.id
            ));
        }
    }
    let vmstate = drives.first().cloned();
    if vmstate.is_none() && reasons.is_empty() {
        reasons.push("This VM has no writable disk to keep snapshots in.".into());
    }
    if vm.system.firmware == Firmware::Uefi {
        drives.push(EFI_VARS_DRIVE.into());
    }
    let mut warnings = Vec::new();
    if !vm.shared_dirs.is_empty() {
        warnings.push(
            "While a shared folder is mounted in the guest, QEMU can't save the running VM: \
             unmount it first, or take the snapshot while the VM is stopped."
                .into(),
        );
    }
    SnapshotEligibility {
        allowed: reasons.is_empty(),
        reasons,
        warnings,
        drives,
        vmstate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{preset, Drive, DriveInterface, SharedDir};
    use crate::{Arch, OsKind};

    fn disk(id: &str, path: &str) -> Drive {
        let mut d = Drive::new_disk(id, DriveInterface::Virtio);
        d.path = Some(path.into());
        d
    }

    #[test]
    fn qcow2_disks_and_uefi_vars_are_covered() {
        let mut vm = preset(Arch::Aarch64, OsKind::Linux);
        vm.system.firmware = Firmware::Uefi;
        let mut cd = Drive::new_cdrom("cd0", DriveInterface::Usb);
        cd.path = Some("/isos/alpine.iso".into());
        vm.drives = vec![
            disk("disk0", "disks/disk0.qcow2"),
            cd,
            disk("disk1", "disks/d1.QCOW2"),
        ];
        let e = eligibility(&vm);
        assert!(e.allowed, "{e:?}");
        assert!(e.reasons.is_empty());
        assert!(e.warnings.is_empty());
        assert_eq!(e.drives, ["disk0", "disk1", EFI_VARS_DRIVE]);
        assert_eq!(e.vmstate.as_deref(), Some("disk0"));
    }

    #[test]
    fn raw_writable_disks_block_snapshots() {
        let mut vm = preset(Arch::X86_64, OsKind::Linux);
        vm.system.firmware = Firmware::Bios;
        vm.drives = vec![
            disk("disk0", "disks/disk0.qcow2"),
            disk("disk1", "/data/big.img"),
        ];
        let e = eligibility(&vm);
        assert!(!e.allowed);
        assert_eq!(e.reasons.len(), 1);
        assert!(
            e.reasons[0].contains("\"disk1\" (big.img) is a raw image"),
            "{e:?}"
        );
        // Read-only, it no longer matters.
        vm.drives[1].read_only = true;
        let e = eligibility(&vm);
        assert!(e.allowed, "{e:?}");
        assert_eq!(e.drives, ["disk0"]);
    }

    #[test]
    fn a_vm_without_a_writable_disk_has_nowhere_to_keep_them() {
        let mut vm = preset(Arch::X86_64, OsKind::Other);
        vm.drives = vec![Drive::new_cdrom("cd0", DriveInterface::Sata)];
        let e = eligibility(&vm);
        assert!(!e.allowed);
        assert!(e.reasons[0].contains("no writable disk"), "{e:?}");
        // A disk with no image yet doesn't count either.
        let mut empty = Drive::new_disk("disk0", DriveInterface::Virtio);
        empty.path = None;
        vm.drives.push(empty);
        assert!(!eligibility(&vm).allowed);
    }

    #[test]
    fn shared_folders_warn_about_live_snapshots() {
        let mut vm = preset(Arch::Aarch64, OsKind::Linux);
        vm.drives = vec![disk("disk0", "disks/disk0.qcow2")];
        vm.shared_dirs = vec![SharedDir {
            host_path: "/Users/me/x".into(),
            tag: "x".into(),
            read_only: false,
        }];
        let e = eligibility(&vm);
        assert!(e.allowed);
        assert_eq!(e.warnings.len(), 1);
    }
}
