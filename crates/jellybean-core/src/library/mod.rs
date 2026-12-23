//! The VM library: a folder of `.jellybean` bundles.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;

use crate::config::VmConfig;
use crate::Result;

mod archive;
mod bundle;
mod clone;
mod create;
mod migrate;
mod ops;
mod relocate;

pub use archive::{archive_name, discard_import, export_vm, unpack_archive, Imported, ARCHIVE_EXT};
pub use bundle::{
    bundle_dir, from_toml, move_to_trash, sanitize_name, to_toml, Bundle, BUNDLE_EXT, CONFIG_FILE,
    EFI_VARS_FILE, SUBDIRS,
};
pub use clone::{copy_name, fill_clone, random_mac};
pub use create::{discard_staged, fill_staged, DiskSource, STAGING_PREFIX};
pub use migrate::migrate;
pub use ops::{removable_drive, DriveStatus, HostLimits, NewDiskSpec, Tools};
pub use relocate::{move_library, plan_move, MovePlan};

/// One bundle found by [`Library::list`]. A bundle that can't be read has no
/// `config` and says why in `error`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct VmEntry {
    /// The bundle folder.
    pub path: PathBuf,
    /// Folder name without `.jellybean`; shown when `config` is missing.
    pub folder_name: String,
    pub config: Option<VmConfig>,
    pub error: Option<String>,
    /// When the VM was last started (UTC, `YYYY-MM-DDTHH:MM:SSZ`), from its newest QEMU log.
    pub last_used: Option<String>,
}

/// The VM library rooted at a folder. Every operation takes its paths from here,
/// so tests can use a temporary directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    root: PathBuf,
}

impl Library {
    /// Opens the library at `root`, creating the folder (and parents) if missing.
    pub fn open(root: impl Into<PathBuf>) -> Result<Library> {
        let root = root.into();
        std::fs::create_dir_all(&root)?;
        let lib = Library { root };
        // Folders of creates that never finished (the app was killed meanwhile).
        lib.clean_staging();
        Ok(lib)
    }

    /// Opens the default library (see [`crate::paths::default_library_dir`]).
    pub fn open_default() -> Result<Library> {
        let root = crate::paths::default_library_dir().ok_or_else(|| {
            crate::Error::NotFound("No home directory to put the VM library in.".into())
        })?;
        Library::open(root)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every `*.jellybean` folder in the root, sorted by name (case-insensitive).
    /// Other files and folders are ignored.
    pub fn list(&self) -> Result<Vec<VmEntry>> {
        let mut entries = Vec::new();
        for item in std::fs::read_dir(&self.root)? {
            let path = item?.path();
            if !path.is_dir() || path.extension().and_then(|e| e.to_str()) != Some(BUNDLE_EXT) {
                continue;
            }
            let folder_name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (config, error) = match Bundle::load(&path) {
                Ok(b) => (Some(b.config), None),
                Err(e) => (None, Some(e.to_string())),
            };
            let last_used = crate::runner::logs::last_started(&path.join("logs"));
            entries.push(VmEntry {
                path,
                folder_name,
                config,
                error,
                last_used,
            });
        }
        entries.sort_by_key(|e| {
            let name = e.config.as_ref().map_or(&e.folder_name, |c| &c.name);
            (name.to_lowercase(), e.folder_name.clone())
        });
        Ok(entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_creates_missing_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("a/b/VMs");
        let lib = Library::open(&root).unwrap();
        assert!(root.is_dir());
        assert_eq!(lib.root(), root);
        // Opening again is fine.
        Library::open(&root).unwrap();
    }

    #[test]
    fn list_finds_bundles_and_reports_broken_ones() {
        use crate::config::OsKind;
        use crate::Arch;

        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path()).unwrap();
        assert!(lib.list().unwrap().is_empty());

        Bundle::create(
            lib.root(),
            &VmConfig::new("zeta", Arch::X86_64, OsKind::Linux),
        )
        .unwrap();
        Bundle::create(
            lib.root(),
            &VmConfig::new("Alpha", Arch::Aarch64, OsKind::Other),
        )
        .unwrap();
        std::fs::create_dir(lib.root().join("Broken.jellybean")).unwrap();
        std::fs::create_dir(lib.root().join("not-a-bundle")).unwrap();
        std::fs::write(lib.root().join("file.jellybean"), "").unwrap();

        let list = lib.list().unwrap();
        let names: Vec<_> = list.iter().map(|e| e.folder_name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Broken", "zeta"]);
        assert_eq!(list[0].config.as_ref().unwrap().arch, Arch::Aarch64);
        assert!(list[0].error.is_none());
        assert!(list[1].config.is_none());
        assert!(list[1].error.as_ref().unwrap().contains("vm.toml"));
    }

    #[test]
    fn open_fails_when_root_is_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("f");
        std::fs::write(&file, "x").unwrap();
        assert!(Library::open(&file).is_err());
    }
}
