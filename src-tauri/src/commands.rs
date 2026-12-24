//! IPC commands exposed to the UI. Each is registered in [`crate::specta_builder`].

use std::path::PathBuf;

use jellybean_core::host::firmware::share_dirs_for;
use jellybean_core::host::keymap::{load_keymap, KeymapEntry};
use jellybean_core::host::{HostInfo, QemuBinaries, SearchPaths};
use jellybean_core::{Arch, Error, Result};

/// Environment variable naming a directory with QEMU binaries to use first. It
/// wins over the Preferences setting (handy for development).
pub const QEMU_DIR_ENV: &str = "JELLYBEAN_QEMU_DIR";

/// The app's version, from Cargo.
#[tauri::command]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Detects QEMU, accelerators, firmware and host resources.
#[tauri::command]
pub async fn host_info() -> Result<HostInfo> {
    tauri::async_runtime::spawn_blocking(detect_host)
        .await
        .map_err(|e| Error::Qemu(format!("host detection failed: {e}")))
}

pub(crate) fn detect_host() -> HostInfo {
    let library = crate::prefs::library_dir().unwrap_or_else(|_| std::env::temp_dir());
    HostInfo::detect(&search_paths(), &library)
}

/// Where to look for QEMU: `$JELLYBEAN_QEMU_DIR` or the Preferences' QEMU folder,
/// then `PATH` and Homebrew.
pub(crate) fn search_paths() -> SearchPaths {
    let user_override = std::env::var_os(QEMU_DIR_ENV)
        .map(PathBuf::from)
        .or_else(|| crate::prefs::current().qemu_dir);
    // Bundled QEMU is decided in M9; until then there is none.
    SearchPaths::from_env(user_override, None)
}

#[cfg(test)]
mod tests {
    #[test]
    fn app_version_matches_cargo() {
        assert_eq!(super::app_version(), env!("CARGO_PKG_VERSION"));
    }

    /// The bundle takes its version from Cargo (no `version` in tauri.conf.json) and
    /// package.json carries the same one.
    #[test]
    fn one_version_everywhere() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let read = |p: &str| -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(root.join(p)).unwrap()).unwrap()
        };
        let conf = read("tauri.conf.json");
        assert!(
            conf.get("version").is_none(),
            "tauri.conf.json must not set a version"
        );
        assert_eq!(conf["identifier"], "dev.jellybean.app");
        assert_eq!(
            read("../package.json")["version"],
            env!("CARGO_PKG_VERSION")
        );
    }

    #[test]
    fn host_info_runs_on_this_machine() {
        let info = tauri::async_runtime::block_on(super::host_info()).unwrap();
        assert!(info.resources.cpu_count >= 1);
        assert_eq!(info.guests.len(), 2);
    }
}

/// How each character is typed on keyboard layout `layout` (a QEMU keymap name), from the
/// keymap of the QEMU in use. The console uses it to press Shift and AltGr itself.
#[tauri::command]
pub async fn keyboard_map(layout: String) -> Result<Vec<KeymapEntry>> {
    tauri::async_runtime::spawn_blocking(move || {
        let bins = QemuBinaries::find(&search_paths());
        let mut dirs: Vec<PathBuf> = Vec::new();
        for d in Arch::ALL
            .iter()
            .filter_map(|&a| bins.system(a))
            .flat_map(share_dirs_for)
        {
            if !dirs.contains(&d) {
                dirs.push(d);
            }
        }
        load_keymap(&dirs, &layout)
    })
    .await
    .map_err(|e| Error::Qemu(format!("reading the keymap failed: {e}")))?
}
