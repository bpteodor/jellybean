//! IPC commands for the VM library.

use std::path::PathBuf;

use matryoshka_core::config::{default_disk_gib, preset, DriveInterface, OsKind, VmConfig};
use matryoshka_core::host::firmware::{locate_firmware, share_dirs_for};
use matryoshka_core::host::resources::host_resources;
use matryoshka_core::host::QemuBinaries;
use matryoshka_core::library::{DriveStatus, HostLimits, NewDiskSpec, Tools, VmEntry};
use matryoshka_core::{Arch, Error, Library, QemuImg, Result};
use serde::{Deserialize, Serialize};
use specta::Type;
use uuid::Uuid;

use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::commands::search_paths;
use crate::state::AppState;

/// A starting configuration for the create form.
#[derive(Debug, Clone, Serialize, Type)]
pub struct VmPreset {
    pub config: VmConfig,
    /// Suggested size of the new disk.
    pub disk_gib: u32,
}

/// Progress of a long operation started by the UI, which chose `op_id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct OpProgress {
    pub op_id: String,
    /// 0–100.
    pub percent: f32,
}

/// Every VM in the library, sorted by name. Broken bundles are included with an error.
#[tauri::command]
pub async fn list_vms(state: State<'_, AppState>) -> Result<Vec<VmEntry>> {
    state.run(|lib| lib.list()).await
}

#[tauri::command]
pub async fn get_vm(state: State<'_, AppState>, id: Uuid) -> Result<VmEntry> {
    state.run(move |lib| lib.get(id)).await
}

/// The preset for `arch` and `os`, to fill the create form.
#[tauri::command]
pub fn vm_preset(arch: Arch, os: OsKind) -> VmPreset {
    VmPreset {
        config: preset(arch, os),
        disk_gib: default_disk_gib(os),
    }
}

/// Creates a VM; `new_disk` creates the images for its new disk drives.
#[tauri::command]
pub async fn create_vm(
    state: State<'_, AppState>,
    config: VmConfig,
    new_disk: Option<NewDiskSpec>,
) -> Result<VmEntry> {
    state
        .run(move |lib| lib.create_vm(&config, new_disk, &tools(), limits(lib)))
        .await
}

/// Saves edited settings (not the name: see `rename_vm`).
#[tauri::command]
pub async fn update_vm(state: State<'_, AppState>, config: VmConfig) -> Result<VmEntry> {
    state
        .run(move |lib| lib.update_vm(&config, limits(lib)))
        .await
}

#[tauri::command]
pub async fn rename_vm(state: State<'_, AppState>, id: Uuid, name: String) -> Result<VmEntry> {
    state.run(move |lib| lib.rename_vm(id, &name)).await
}

/// Moves the VM's bundle to the Trash.
#[tauri::command]
pub async fn delete_vm(state: State<'_, AppState>, id: Uuid) -> Result<()> {
    state.run(move |lib| lib.delete_vm(id)).await
}

/// `qemu-img` and the edk2 firmware of the QEMU install.
/// Imports a disk image (raw, qcow2, vmdk, vdi, …) into the VM's bundle as a new
/// qcow2 disk, emitting `op-progress` events for `op_id` while it converts.
///
/// The library lock is held only to reserve the file and to attach the drive, so
/// other commands keep working during a long conversion.
#[tauri::command]
pub async fn import_disk(
    app: AppHandle,
    state: State<'_, AppState>,
    op_id: String,
    vm_id: Uuid,
    source: PathBuf,
    interface: DriveInterface,
) -> Result<VmEntry> {
    let (dir, drive) = state
        .run(move |lib| {
            let bundle = lib.find(vm_id)?;
            let drive = bundle.reserve_disk(interface)?;
            Ok((bundle.dir, drive))
        })
        .await?;
    let dst = drive.resolve(&dir).expect("new disks have a path");

    let convert = {
        let dst = dst.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let Some(img) = tools().qemu_img else {
                let mut part = dst.into_os_string();
                part.push(".part");
                let _ = std::fs::remove_file(part);
                return Err(Error::NotFound(
                    "qemu-img was not found: install QEMU to import disks.".into(),
                ));
            };
            let mut last = -1.0_f32;
            img.convert_to_qcow2(&source, &dst, |percent| {
                // Every whole percent at most, plus the final 100.
                if percent >= last + 1.0 || percent >= 100.0 {
                    last = percent;
                    let _ = OpProgress {
                        op_id: op_id.clone(),
                        percent,
                    }
                    .emit(&app);
                }
            })
        })
    };
    convert
        .await
        .map_err(|e| Error::Busy(format!("The import task failed: {e}")))??;

    state
        .run(move |lib| {
            let mut bundle = lib.find(vm_id)?;
            if let Err(e) = bundle.attach_drive(drive) {
                let _ = std::fs::remove_file(&dst);
                return Err(e);
            }
            lib.get(vm_id)
        })
        .await
}

/// Format and size of each of the VM's drive images.
#[tauri::command]
pub async fn vm_drives(state: State<'_, AppState>, id: Uuid) -> Result<Vec<DriveStatus>> {
    state
        .run(move |lib| lib.drive_status(id, tools().qemu_img.as_ref()))
        .await
}

/// Shows the VM's bundle in Finder (Explorer / the file manager elsewhere).
#[tauri::command]
pub async fn show_vm_in_finder(state: State<'_, AppState>, id: Uuid) -> Result<()> {
    let path = state.run(move |lib| Ok(lib.get(id)?.path)).await?;
    reveal(&path)
}

/// Opens the system file manager with `path` selected (argument vector, no shell).
fn reveal(path: &std::path::Path) -> Result<()> {
    use std::process::Command;
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg("-R").arg(path);
        c
    };
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(path);
        let mut c = Command::new("explorer");
        c.arg(arg);
        c
    };
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(path.parent().unwrap_or(path));
        c
    };
    cmd.spawn()?;
    Ok(())
}

pub(crate) fn tools() -> Tools {
    let bins = QemuBinaries::find(&search_paths());
    let dirs: Vec<_> = Arch::ALL
        .iter()
        .filter_map(|&a| bins.system(a))
        .chain(bins.img.as_deref())
        .flat_map(share_dirs_for)
        .collect();
    Tools {
        qemu_img: bins.img.map(QemuImg::new),
        firmware: locate_firmware(&dirs),
    }
}

pub(crate) fn limits(lib: &Library) -> HostLimits {
    let r = host_resources(lib.root());
    HostLimits {
        cpus: r.cpu_count,
        memory_mib: r.memory_mib,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_command_suggests_disk_size() {
        let p = vm_preset(Arch::X86_64, OsKind::Windows);
        assert_eq!(p.config.os, OsKind::Windows);
        assert_eq!(p.disk_gib, 64);
    }

    #[test]
    fn host_limits_are_positive() {
        let tmp = tempfile::tempdir().unwrap();
        let l = limits(&Library::open(tmp.path()).unwrap());
        assert!(l.cpus >= 1 && l.memory_mib > 0);
    }
}
