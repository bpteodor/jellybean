//! What is in a running VM's CD drives, as QEMU reports it (`query-block`).

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;
use specta::Type;

/// One removable drive of a running VM.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct MediaState {
    /// The drive's id in `vm.toml`, e.g. `cd0`.
    pub drive_id: String,
    /// The image in the drive; `None` when it is empty (or the tray is open with no disc).
    pub path: Option<PathBuf>,
    /// The guest (or an eject) opened the tray.
    pub tray_open: bool,
}

/// A removable block device QEMU reports, with the id its media commands take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovableDevice {
    /// What `eject` / `blockdev-change-medium` take as `id`: the qdev id (`dev-cd0`) or,
    /// for a USB CD-ROM, the QOM path of the SCSI device inside it.
    pub qdev: String,
    pub media: MediaState,
}

/// The removable devices in a `query-block` reply that belong to Jellybean drives
/// (their device id is `dev-<drive id>`), in QEMU's order.
pub fn parse_query_block(reply: &Value) -> Vec<RemovableDevice> {
    let Some(blocks) = reply.as_array() else {
        return Vec::new();
    };
    blocks
        .iter()
        .filter(|b| b.get("removable").and_then(Value::as_bool) == Some(true))
        .filter_map(|b| {
            let qdev = b.get("qdev")?.as_str()?;
            let drive_id = drive_of(qdev)?;
            Some(RemovableDevice {
                qdev: qdev.to_owned(),
                media: MediaState {
                    drive_id: drive_id.to_owned(),
                    path: b
                        .pointer("/inserted/file")
                        .and_then(Value::as_str)
                        .map(PathBuf::from),
                    tray_open: b.get("tray_open").and_then(Value::as_bool) == Some(true),
                },
            })
        })
        .collect()
}

/// The drive id in a device id `dev-<id>` or a QOM path below
/// `/machine/peripheral/dev-<id>/`.
fn drive_of(qdev: &str) -> Option<&str> {
    let name = match qdev.strip_prefix("/machine/peripheral/") {
        Some(rest) => rest.split('/').next()?,
        None => qdev,
    };
    name.strip_prefix("dev-").filter(|id| !id.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_scsi_ide_and_usb_cd_drives() {
        // As QEMU 11 reports a SCSI CD (empty), a USB CD (filled) and a disk.
        let reply = json!([
            { "device": "", "qdev": "dev-cd0", "removable": true, "tray_open": false, "locked": false },
            {
                "device": "", "qdev": "/machine/peripheral/dev-cd1/dev-cd1.0/legacy[0]",
                "removable": true, "tray_open": true,
                "inserted": { "file": "/isos/alpine.iso", "ro": true }
            },
            { "device": "", "qdev": "dev-disk0", "removable": false, "inserted": { "file": "disks/disk0.qcow2" } },
            { "device": "", "qdev": "/machine/unattached/device[3]", "removable": true }
        ]);
        assert_eq!(
            parse_query_block(&reply),
            [
                RemovableDevice {
                    qdev: "dev-cd0".into(),
                    media: MediaState {
                        drive_id: "cd0".into(),
                        path: None,
                        tray_open: false
                    }
                },
                RemovableDevice {
                    qdev: "/machine/peripheral/dev-cd1/dev-cd1.0/legacy[0]".into(),
                    media: MediaState {
                        drive_id: "cd1".into(),
                        path: Some("/isos/alpine.iso".into()),
                        tray_open: true
                    }
                },
            ]
        );
        assert!(parse_query_block(&json!({})).is_empty());
    }

    #[test]
    fn drive_ids_come_from_the_device_id() {
        assert_eq!(drive_of("dev-cd0"), Some("cd0"));
        assert_eq!(
            drive_of("/machine/peripheral/dev-cd2/dev-cd2.0/legacy[0]"),
            Some("cd2")
        );
        assert_eq!(drive_of("dev-"), None);
        assert_eq!(drive_of("ide0-cd0"), None);
        assert_eq!(drive_of("/machine/peripheral-anon/device[0]"), None);
    }
}
