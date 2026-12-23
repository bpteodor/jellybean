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
    /// The bundle lives outside the library ("Add Existing VM…"); removing it only
    /// forgets the reference.
    pub external: bool,
}

/// The VM library rooted at a folder. Every operation takes its paths from here,
/// so tests can use a temporary directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    root: PathBuf,
    /// Bundles outside `root` that belong to the library too.
    external: Vec<PathBuf>,
}

impl Library {
    /// Opens the library at `root`, creating the folder (and parents) if missing.
    pub fn open(root: impl Into<PathBuf>) -> Result<Library> {
        let root = root.into();
        std::fs::create_dir_all(&root)?;
        let lib = Library {
            root,
            external: Vec::new(),
        };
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

    /// The library with these bundle folders outside its root added to it.
    pub fn with_external(mut self, paths: Vec<PathBuf>) -> Library {
        self.external = paths;
        self
    }

    /// The bundle folders outside the root.
    pub fn external(&self) -> &[PathBuf] {
        &self.external
    }

    /// Checks that `dir` can be added as an existing VM: a readable `*.jellybean`
    /// folder, outside the library folder, not added yet, whose VM id the library
    /// doesn't have. Returns its bundle.
    pub fn check_external(&self, dir: &Path) -> Result<Bundle> {
        let name = dir.file_name().unwrap_or_default().to_string_lossy();
        if !dir.is_dir() || dir.extension().and_then(|e| e.to_str()) != Some(BUNDLE_EXT) {
            return Err(crate::Error::InvalidConfig(format!(
                "{name} is not a Jellybean VM: choose a folder whose name ends in .{BUNDLE_EXT}."
            )));
        }
        let canon = std::fs::canonicalize(dir)?;
        let root = std::fs::canonicalize(&self.root)?;
        let known = self
            .external
            .iter()
            .any(|p| std::fs::canonicalize(p).is_ok_and(|c| c == canon));
        if canon.parent() == Some(root.as_path()) || known {
            return Err(crate::Error::InvalidConfig(format!(
                "{name} is already in the library."
            )));
        }
        let bundle = Bundle::load(&canon)?;
        if let Ok(other) = self.find(bundle.config.id) {
            return Err(crate::Error::InvalidConfig(format!(
                "\"{}\" in the library is the same VM (a copy of this folder). Remove it or \
                 import a copy instead.",
                other.config.name
            )));
        }
        Ok(bundle)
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
                external: false,
            });
        }
        for path in &self.external {
            let folder_name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (config, error) = if path.is_dir() {
                match Bundle::load(path) {
                    Ok(b) => (Some(b.config), None),
                    Err(e) => (None, Some(e.to_string())),
                }
            } else {
                (
                    None,
                    Some(format!(
                        "{} is missing: moved, renamed, or on a disk that isn't connected.",
                        path.display()
                    )),
                )
            };
            entries.push(VmEntry {
                path: path.clone(),
                last_used: crate::runner::logs::last_started(&path.join("logs")),
                folder_name,
                config,
                error,
                external: true,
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

    #[test]
    fn external_bundles_are_listed_found_and_checked() {
        use crate::config::OsKind;
        use crate::Arch;

        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        let inside = Bundle::create(
            lib.root(),
            &VmConfig::new("Inside", Arch::Aarch64, OsKind::Linux),
        )
        .unwrap();
        let elsewhere = tmp.path().join("Elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        let out = Bundle::create(
            &elsewhere,
            &VmConfig::new("Outside", Arch::Aarch64, OsKind::Linux),
        )
        .unwrap();

        // What may be added.
        assert_eq!(
            lib.check_external(&out.dir).unwrap().config.id,
            out.config.id
        );
        let not_bundle = tmp.path().join("plain");
        std::fs::create_dir(&not_bundle).unwrap();
        let e = lib.check_external(&not_bundle).unwrap_err();
        assert!(e.to_string().contains("is not a Jellybean VM"), "{e}");
        let e = lib.check_external(&inside.dir).unwrap_err();
        assert!(e.to_string().contains("already in the library"), "{e}");
        let copy = tmp.path().join("Copy/Inside.jellybean");
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::create_dir(&copy).unwrap();
        std::fs::copy(inside.dir.join(CONFIG_FILE), copy.join(CONFIG_FILE)).unwrap();
        let e = lib.check_external(&copy).unwrap_err();
        assert!(e.to_string().contains("is the same VM"), "{e}");

        let gone = tmp.path().join("Unplugged/Gone.jellybean");
        let lib = lib.with_external(vec![out.dir.clone(), gone.clone()]);
        let e = lib.check_external(&out.dir).unwrap_err();
        assert!(e.to_string().contains("already in the library"), "{e}");
        let list = lib.list().unwrap();
        assert_eq!(list.len(), 3);
        let outside = list.iter().find(|e| e.path == out.dir).unwrap();
        assert!(outside.external && outside.config.is_some());
        let missing = list.iter().find(|e| e.path == gone).unwrap();
        assert!(missing.external && missing.config.is_none());
        assert!(missing.error.as_deref().unwrap().contains("is missing"));
        assert!(!list.iter().find(|e| e.path == inside.dir).unwrap().external);

        // Found and changed like any VM, but never trashed.
        assert!(lib.get(out.config.id).unwrap().external);
        let e = lib.delete_vm(out.config.id).unwrap_err();
        assert!(e.to_string().contains("Remove it from Jellybean"), "{e}");
        assert!(out.dir.exists());
        assert!(lib.set_notes(out.config.id, "hi").unwrap().external);
    }
}
