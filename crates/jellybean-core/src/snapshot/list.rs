//! Listing a VM's snapshots: per image from `qemu-img info` (stopped) or QMP
//! `query-named-block-nodes` (running), combined into one list by name.

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;
use specta::Type;

use super::ops::images;
use crate::disk::{ImageSnapshot, QemuImg};
use crate::library::Bundle;
use crate::runner::{Supervisor, VmState};
use crate::Result;

/// One snapshot of the whole VM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct VmSnapshot {
    pub name: String,
    /// When it was taken, seconds since the Unix epoch.
    #[specta(type = f64)]
    pub date_sec: u64,
    /// The nanoseconds of `date_sec` (for ordering).
    #[serde(skip)]
    pub date_nsec: u64,
    /// Bytes of saved memory and device state (0: taken while the VM was stopped).
    #[specta(type = f64)]
    pub vm_state_size: u64,
    /// It holds memory state: restoring it resumes the guest where it was.
    pub has_state: bool,
    /// Every image the VM has now holds it. When false (a disk was added since, or a
    /// snapshot was made outside Jellybean) restoring it is refused.
    pub complete: bool,
}

/// Combines the snapshots of each image (the first is the memory-state disk) into one
/// list, oldest first.
pub fn combine(per_image: &[Vec<ImageSnapshot>]) -> Vec<VmSnapshot> {
    let mut out: Vec<VmSnapshot> = Vec::new();
    for list in per_image {
        for s in list {
            match out.iter_mut().find(|v| v.name == s.name) {
                Some(v) => {
                    v.vm_state_size = v.vm_state_size.max(s.vm_state_size);
                    if (s.date_sec, s.date_nsec) < (v.date_sec, v.date_nsec) {
                        (v.date_sec, v.date_nsec) = (s.date_sec, s.date_nsec);
                    }
                }
                None => out.push(VmSnapshot {
                    name: s.name.clone(),
                    date_sec: s.date_sec,
                    date_nsec: s.date_nsec,
                    vm_state_size: s.vm_state_size,
                    has_state: false,
                    complete: false,
                }),
            }
        }
    }
    for v in &mut out {
        v.has_state = v.vm_state_size > 0;
        v.complete = per_image
            .iter()
            .all(|list| list.iter().any(|s| s.name == v.name));
    }
    out.sort_by(|a, b| {
        (a.date_sec, a.date_nsec)
            .cmp(&(b.date_sec, b.date_nsec))
            .then(a.name.cmp(&b.name))
    });
    out
}

/// The snapshots of a stopped VM.
pub fn list_offline(bundle: &Bundle, img: &QemuImg) -> Result<Vec<VmSnapshot>> {
    let per_image = images(bundle)
        .iter()
        .map(|(_, path)| img.snapshots(path))
        .collect::<Result<Vec<_>>>()?;
    Ok(combine(&per_image))
}

/// The snapshots of each of `images` as `query-named-block-nodes` reports them: the
/// qcow2 node whose file is that image (QEMU reports paths as Jellybean passed them,
/// relative to the bundle). An image QEMU doesn't have open counts as having none.
pub fn from_named_nodes(
    reply: &Value,
    bundle_dir: &Path,
    images: &[PathBuf],
) -> Vec<Vec<ImageSnapshot>> {
    let nodes: Vec<(PathBuf, Vec<ImageSnapshot>)> = reply
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n.get("drv").and_then(Value::as_str) == Some("qcow2"))
        .filter_map(|n| {
            let file = bundle_dir.join(n.get("file")?.as_str()?);
            let snaps = n
                .pointer("/image/snapshots")
                .cloned()
                .map(|v| serde_json::from_value(v).unwrap_or_default())
                .unwrap_or_default();
            Some((file, snaps))
        })
        .collect();
    images
        .iter()
        .map(|img| {
            nodes
                .iter()
                .find(|(f, _)| same_file(f, img))
                .map(|(_, s)| s.clone())
                .unwrap_or_default()
        })
        .collect()
}

fn same_file(a: &Path, b: &Path) -> bool {
    a == b
        || matches!(
            (std::fs::canonicalize(a), std::fs::canonicalize(b)),
            (Ok(x), Ok(y)) if x == y
        )
}

impl Supervisor {
    /// The snapshots of the running VM, as its QEMU sees them.
    pub async fn snapshot_list(&self, bundle: &Bundle) -> Result<Vec<VmSnapshot>> {
        let qmp = self.qmp_in(
            bundle.config.id,
            &[VmState::Running, VmState::Paused],
            "list the snapshots of",
        )?;
        let reply = qmp
            .execute(
                "query-named-block-nodes",
                Some(serde_json::json!({ "flat": true })),
            )
            .await?;
        let paths: Vec<PathBuf> = images(bundle).into_iter().map(|(_, p)| p).collect();
        Ok(combine(&from_named_nodes(&reply, &bundle.dir, &paths)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snap(name: &str, date: u64, state: u64) -> ImageSnapshot {
        ImageSnapshot {
            id: "1".into(),
            name: name.into(),
            vm_state_size: state,
            date_sec: date,
            date_nsec: 0,
        }
    }

    #[test]
    fn combines_images_by_name() {
        let disk = vec![
            snap("live", 20, 4096),
            snap("cold", 10, 0),
            snap("old", 5, 0),
        ];
        let vars = vec![snap("cold", 10, 0), snap("live", 21, 0)];
        let list = combine(&[disk, vars]);
        let rows: Vec<_> = list
            .iter()
            .map(|s| (s.name.as_str(), s.date_sec, s.has_state, s.complete))
            .collect();
        assert_eq!(
            rows,
            [
                ("old", 5, false, false),
                ("cold", 10, false, true),
                ("live", 20, true, true)
            ]
        );
        assert_eq!(list[2].vm_state_size, 4096);
        assert!(combine(&[]).is_empty());
    }

    #[test]
    fn reads_snapshots_from_named_nodes() {
        let dir = Path::new("/vms/a.jellybean");
        let reply = json!([
            { "node-name": "#block478", "drv": "qcow2", "file": "efi/vars.qcow2", "image": {} },
            { "node-name": "#block398", "drv": "file", "file": "efi/vars.qcow2" },
            { "node-name": "disk0", "drv": "qcow2", "file": "disks/disk0.qcow2", "image": { "snapshots": [
                { "icount": 0, "vm-clock-nsec": 0, "name": "cold", "date-sec": 7, "date-nsec": 0,
                  "vm-clock-sec": 0, "id": "1", "vm-state-size": 0 } ] } }
        ]);
        let images = [
            dir.join("disks/disk0.qcow2"),
            dir.join("efi/vars.qcow2"),
            dir.join("disks/gone.qcow2"),
        ];
        let per = from_named_nodes(&reply, dir, &images);
        assert_eq!(per, vec![vec![snap("cold", 7, 0)], vec![], vec![]]);
    }
}
