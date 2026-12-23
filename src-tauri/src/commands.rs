//! IPC commands exposed to the UI. Each is registered in [`crate::specta_builder`].

use std::path::PathBuf;

use jellybean_core::host::{HostInfo, SearchPaths};
use jellybean_core::{Error, Result};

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

    #[test]
    fn host_info_runs_on_this_machine() {
        let info = tauri::async_runtime::block_on(super::host_info()).unwrap();
        assert!(info.resources.cpu_count >= 1);
        assert_eq!(info.guests.len(), 2);
    }
}
