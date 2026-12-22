//! The VM library: a folder of `.matryoshka` bundles.

use std::path::{Path, PathBuf};

use crate::Result;

mod bundle;

pub use bundle::{bundle_dir, sanitize_name, to_toml, Bundle, BUNDLE_EXT, CONFIG_FILE, SUBDIRS};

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
        Ok(Library { root })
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
    fn open_fails_when_root_is_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("f");
        std::fs::write(&file, "x").unwrap();
        assert!(Library::open(&file).is_err());
    }
}
