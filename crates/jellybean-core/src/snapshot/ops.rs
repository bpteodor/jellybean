//! Taking, restoring and deleting snapshots: through QMP jobs while the VM runs, with
//! `qemu-img snapshot` on each image while it is stopped.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use super::{eligibility, EFI_VARS_DRIVE};
use crate::disk::{QemuImg, SnapshotOp};
use crate::library::{Bundle, EFI_VARS_FILE};
use crate::runner::{Supervisor, VmState};
use crate::{Error, Result};

/// A snapshot to resume from on the next start, relative to the bundle. Written when a
/// snapshot with memory state is restored while the VM is stopped. (QEMU's own `-loadvm`
/// can't be used: it looks for the memory state in the first writable image, which on
/// UEFI VMs is the variable store, not the disk Jellybean saved it to.)
pub const LOADVM_FILE: &str = "run/loadvm";

/// The longest snapshot name.
pub const MAX_NAME: usize = 64;

/// Checks a snapshot name and returns it trimmed. Names made only of digits are refused:
/// QEMU would take them for snapshot ids.
pub fn check_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::InvalidConfig("Give the snapshot a name.".into()));
    }
    if name.chars().count() > MAX_NAME {
        return Err(Error::InvalidConfig(format!(
            "Snapshot names are limited to {MAX_NAME} characters."
        )));
    }
    if name.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::InvalidConfig(
            "A snapshot name needs at least one letter or symbol, not only digits.".into(),
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(Error::InvalidConfig(
            "Snapshot names can't contain control characters.".into(),
        ));
    }
    Ok(name.to_owned())
}

/// The images a snapshot covers, by drive id (see [`super::SnapshotEligibility::drives`]).
pub fn images(bundle: &Bundle) -> Vec<(String, PathBuf)> {
    let e = eligibility(&bundle.config);
    e.drives
        .iter()
        .filter_map(|id| {
            if id == EFI_VARS_DRIVE {
                return Some((id.clone(), bundle.dir.join(EFI_VARS_FILE)));
            }
            let d = bundle.config.drives.iter().find(|d| &d.id == id)?;
            Some((id.clone(), d.resolve(&bundle.dir)?))
        })
        .collect()
}

fn needs_eligible(bundle: &Bundle) -> Result<()> {
    let e = eligibility(&bundle.config);
    if e.allowed {
        Ok(())
    } else {
        Err(Error::InvalidConfig(e.reasons.join(" ")))
    }
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Takes snapshot `name` of a stopped VM: disk state only. All images get it or none.
pub fn take_offline(bundle: &Bundle, img: &QemuImg, name: &str) -> Result<()> {
    let name = check_name(name)?;
    needs_eligible(bundle)?;
    let images = images(bundle);
    for (_, path) in &images {
        if img.snapshots(path)?.iter().any(|s| s.name == name) {
            return Err(Error::InvalidConfig(format!(
                "A snapshot called \"{name}\" already exists."
            )));
        }
    }
    let mut done = Vec::new();
    for (_, path) in &images {
        if let Err(e) = img.snapshot(SnapshotOp::Create, path, &name) {
            for p in done {
                let _ = img.snapshot(SnapshotOp::Delete, p, &name);
            }
            return Err(e);
        }
        done.push(path);
    }
    Ok(())
}

/// Restores snapshot `name` of a stopped VM. Every image must have it (a disk added
/// later would be left as it is). If the snapshot also holds memory state, the next
/// start resumes from it (see [`LOADVM_FILE`]); else the guest boots from the restored
/// disks.
pub fn restore_offline(bundle: &Bundle, img: &QemuImg, name: &str) -> Result<()> {
    let images = images(bundle);
    let mut with_state = false;
    for (id, path) in &images {
        let list = img.snapshots(path)?;
        let Some(s) = list.iter().find(|s| s.name == name) else {
            return Err(Error::InvalidConfig(format!(
                "Drive \"{id}\" ({}) has no snapshot \"{name}\": it was probably added after \
                 the snapshot was taken, so restoring would mix old and new disks.",
                file_name(path)
            )));
        };
        with_state |= s.vm_state_size > 0;
    }
    for (_, path) in &images {
        img.snapshot(SnapshotOp::Apply, path, name)?;
    }
    let pending = bundle.dir.join(LOADVM_FILE);
    if with_state {
        std::fs::create_dir_all(bundle.dir.join("run"))?;
        std::fs::write(&pending, name)?;
    } else if pending.exists() {
        std::fs::remove_file(&pending)?;
    }
    Ok(())
}

/// Deletes snapshot `name` from every image of a stopped VM that has it.
pub fn delete_offline(bundle: &Bundle, img: &QemuImg, name: &str) -> Result<()> {
    let mut found = false;
    for (_, path) in images(bundle) {
        if img.snapshots(&path)?.iter().any(|s| s.name == name) {
            img.snapshot(SnapshotOp::Delete, &path, name)?;
            found = true;
        }
    }
    if !found {
        return Err(Error::NotFound(format!("There is no snapshot \"{name}\".")));
    }
    let pending = bundle.dir.join(LOADVM_FILE);
    if std::fs::read_to_string(&pending).is_ok_and(|t| t == name) {
        std::fs::remove_file(&pending)?;
    }
    Ok(())
}

/// The snapshot the next start should resume from, taken out of the bundle: it applies
/// to one start only.
pub fn take_pending_loadvm(bundle_dir: &std::path::Path) -> Option<String> {
    let path = bundle_dir.join(LOADVM_FILE);
    let tag = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let tag = tag.trim().to_owned();
    (!tag.is_empty()).then_some(tag)
}

static JOBS: AtomicU64 = AtomicU64::new(1);

fn job_id(op: &str) -> String {
    format!("jb-{op}-{}", JOBS.fetch_add(1, Ordering::Relaxed))
}

/// A live snapshot waits until QEMU has run this long. Saving the memory state in the
/// first moments after start makes QEMU 11.2 abort under HVF on Apple silicon
/// (`HV_ERROR` in `hvf-all.c`); a couple of seconds in, it is reliable.
pub const SETTLE: std::time::Duration = std::time::Duration::from_secs(3);

/// States in which QMP snapshot jobs run.
const LIVE: &[VmState] = &[VmState::Running, VmState::Paused];

impl Supervisor {
    /// Takes snapshot `name` of the running VM: disks, memory and device state. QEMU
    /// pauses the guest while it saves and resumes it after.
    pub async fn snapshot_save(&self, bundle: &Bundle, name: &str) -> Result<()> {
        let name = check_name(name)?;
        let e = eligibility(&bundle.config);
        if !e.allowed {
            return Err(Error::InvalidConfig(e.reasons.join(" ")));
        }
        let vmstate = e.vmstate.expect("allowed means a writable disk");
        let qmp = self.qmp_in(bundle.config.id, LIVE, "take a snapshot of")?;
        if let Some(up) = self.uptime(bundle.config.id) {
            if up < SETTLE {
                tokio::time::sleep(SETTLE - up).await;
            }
        }
        let devices = writable_nodes(&qmp).await?;
        qmp.snapshot_save(&job_id("save"), &name, &vmstate, &devices)
            .await
            .map_err(|e| live_error(e, bundle))
    }

    /// Restores snapshot `name` into the running VM. It needs memory state: a snapshot
    /// taken while the VM was stopped is restored while it is stopped.
    pub async fn snapshot_load(&self, bundle: &Bundle, name: &str) -> Result<()> {
        let vmstate = eligibility(&bundle.config).vmstate.ok_or_else(|| {
            Error::InvalidConfig("This VM has no writable disk to restore from.".into())
        })?;
        let qmp = self.qmp_in(bundle.config.id, LIVE, "restore a snapshot of")?;
        let devices = writable_nodes(&qmp).await?;
        qmp.snapshot_load(&job_id("load"), name, &vmstate, &devices)
            .await
            .map_err(|e| live_error(e, bundle))
    }

    /// Deletes snapshot `name` from every image of the running VM that has it.
    pub async fn snapshot_delete(&self, bundle: &Bundle, name: &str) -> Result<()> {
        let qmp = self.qmp_in(bundle.config.id, LIVE, "delete a snapshot of")?;
        let devices = writable_nodes(&qmp).await?;
        qmp.snapshot_delete(&job_id("delete"), name, &devices)
            .await
            .map_err(|e| live_error(e, bundle))
    }
}

/// Loads snapshot `tag` into a QEMU started paused for it (see [`LOADVM_FILE`]).
pub(crate) async fn load_at_start(
    qmp: &jellybean_qmp::Qmp,
    tag: &str,
    vmstate: &str,
) -> jellybean_qmp::Result<()> {
    let devices = match writable_nodes(qmp).await {
        Ok(d) => d,
        Err(_) => return Err(jellybean_qmp::QmpError::Disconnected),
    };
    qmp.snapshot_load(&job_id("resume"), tag, vmstate, &devices)
        .await
}

/// The block nodes the guest can write (disks and UEFI variables), by node name.
async fn writable_nodes(qmp: &jellybean_qmp::Qmp) -> Result<Vec<String>> {
    let blocks = qmp.execute("query-block", None).await?;
    Ok(blocks
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| b.get("inserted"))
        .filter(|i| i.get("ro").and_then(Value::as_bool) == Some(false))
        .filter_map(|i| {
            i.get("node-name")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .collect())
}

/// QEMU's job error, with a hint where we know one.
fn live_error(e: jellybean_qmp::QmpError, bundle: &Bundle) -> Error {
    let msg = e.to_string();
    if msg.contains("VirtFS") || msg.contains("9p") {
        return Error::Busy(format!(
            "{msg} Unmount the shared folders in the guest, or shut down {} and take the \
             snapshot while it is stopped.",
            bundle.config.name
        ));
    }
    if msg.contains("does not contain") || msg.contains("no VM state") {
        return Error::InvalidConfig(format!(
            "{msg} This snapshot was taken while the VM was stopped: shut it down to restore it."
        ));
    }
    Error::Qemu(msg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{preset, Drive, DriveInterface, Firmware};
    use crate::{Arch, OsKind};

    #[test]
    fn names_are_checked() {
        assert_eq!(check_name("  before update ").unwrap(), "before update");
        for bad in ["", "   ", "12", "a\nb"] {
            assert!(
                matches!(check_name(bad), Err(Error::InvalidConfig(_))),
                "{bad:?}"
            );
        }
        assert!(check_name(&"x".repeat(MAX_NAME)).is_ok());
        assert!(check_name(&"x".repeat(MAX_NAME + 1)).is_err());
        assert!(check_name("v2").is_ok());
    }

    fn uefi_bundle(root: &std::path::Path, img: &QemuImg) -> Bundle {
        let mut vm = preset(Arch::Aarch64, OsKind::Linux);
        vm.name = "Snap".into();
        vm.system.firmware = Firmware::Uefi;
        let mut ro = Drive::new_disk("disk1", DriveInterface::Virtio);
        ro.path = Some("disks/ro.img".into());
        ro.read_only = true;
        vm.drives = vec![Drive::new_disk("disk0", DriveInterface::Virtio), ro];
        let b = Bundle::create(root, &vm).unwrap();
        img.create_qcow2(&b.dir.join("disks/disk0.qcow2"), 1)
            .unwrap();
        std::fs::create_dir_all(b.dir.join("efi")).unwrap();
        img.create_qcow2(&b.dir.join(EFI_VARS_FILE), 1).unwrap();
        std::fs::write(b.dir.join("disks/ro.img"), "raw").unwrap();
        b
    }

    fn names(img: &QemuImg, b: &Bundle) -> Vec<Vec<String>> {
        images(b)
            .iter()
            .map(|(_, p)| {
                img.snapshots(p)
                    .unwrap()
                    .into_iter()
                    .map(|s| s.name)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn offline_snapshots_cover_disks_and_uefi_vars() {
        let Some(img) = crate::disk::tests::real_qemu_img() else {
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let b = uefi_bundle(tmp.path(), &img);
        let ids: Vec<_> = images(&b).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, ["disk0", EFI_VARS_DRIVE]);

        take_offline(&b, &img, "clean").unwrap();
        take_offline(&b, &img, "later").unwrap();
        assert!(matches!(
            take_offline(&b, &img, "clean"),
            Err(Error::InvalidConfig(_))
        ));
        assert_eq!(names(&img, &b), vec![vec!["clean", "later"]; 2]);

        // Disk-only snapshots resume nothing.
        restore_offline(&b, &img, "clean").unwrap();
        assert!(!b.dir.join(LOADVM_FILE).exists());
        delete_offline(&b, &img, "later").unwrap();
        assert_eq!(names(&img, &b), vec![vec!["clean"]; 2]);
        assert!(matches!(
            delete_offline(&b, &img, "later"),
            Err(Error::NotFound(_))
        ));

        // A disk added after the snapshot makes restoring it refuse.
        img.snapshot(SnapshotOp::Create, &b.dir.join("disks/disk0.qcow2"), "half")
            .unwrap();
        let err = restore_offline(&b, &img, "half").unwrap_err();
        assert!(err.to_string().contains("efi-vars"), "{err}");
    }

    #[test]
    fn a_pending_loadvm_applies_once() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(take_pending_loadvm(tmp.path()), None);
        std::fs::create_dir_all(tmp.path().join("run")).unwrap();
        std::fs::write(tmp.path().join(LOADVM_FILE), "before\n").unwrap();
        assert_eq!(take_pending_loadvm(tmp.path()).as_deref(), Some("before"));
        assert_eq!(take_pending_loadvm(tmp.path()), None);
    }
}
