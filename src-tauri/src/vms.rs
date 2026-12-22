//! IPC commands for the VM library.

use matryoshka_core::config::{default_disk_gib, preset, OsKind, VmConfig};
use matryoshka_core::host::firmware::{locate_firmware, share_dirs_for};
use matryoshka_core::host::resources::host_resources;
use matryoshka_core::host::QemuBinaries;
use matryoshka_core::library::{HostLimits, NewDiskSpec, Tools, VmEntry};
use matryoshka_core::{Arch, Library, QemuImg, Result};
use serde::Serialize;
use specta::Type;
use uuid::Uuid;

use tauri::State;

use crate::commands::search_paths;
use crate::state::AppState;

/// A starting configuration for the create form.
#[derive(Debug, Clone, Serialize, Type)]
pub struct VmPreset {
    pub config: VmConfig,
    /// Suggested size of the new disk.
    pub disk_gib: u32,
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
