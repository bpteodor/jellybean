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

use crate::commands::search_paths;

/// A starting configuration for the create form.
#[derive(Debug, Clone, Serialize, Type)]
pub struct VmPreset {
    pub config: VmConfig,
    /// Suggested size of the new disk.
    pub disk_gib: u32,
}

/// Every VM in the library, sorted by name. Broken bundles are included with an error.
#[tauri::command]
pub fn list_vms() -> Result<Vec<VmEntry>> {
    library()?.list()
}

#[tauri::command]
pub fn get_vm(id: Uuid) -> Result<VmEntry> {
    library()?.get(id)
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
pub fn create_vm(config: VmConfig, new_disk: Option<NewDiskSpec>) -> Result<VmEntry> {
    let lib = library()?;
    lib.create_vm(&config, new_disk, &tools(), limits(&lib))
}

/// Saves edited settings (not the name: see `rename_vm`).
#[tauri::command]
pub fn update_vm(config: VmConfig) -> Result<VmEntry> {
    let lib = library()?;
    lib.update_vm(&config, limits(&lib))
}

#[tauri::command]
pub fn rename_vm(id: Uuid, name: String) -> Result<VmEntry> {
    library()?.rename_vm(id, &name)
}

/// Moves the VM's bundle to the Trash.
#[tauri::command]
pub fn delete_vm(id: Uuid) -> Result<()> {
    library()?.delete_vm(id)
}

pub(crate) fn library() -> Result<Library> {
    Library::open_default()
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
