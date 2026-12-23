//! Shared app state, managed by Tauri.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use jellybean_core::runner::Supervisor;
use jellybean_core::{Error, Library, Result};

/// State shared by all commands. Cheap to clone (it is an `Arc`).
#[derive(Clone, Default)]
pub struct AppState {
    /// The VM library, opened on first use. The lock serialises changes to bundles.
    library: Arc<Mutex<Option<Library>>>,
    /// Library folder to use instead of the default (tests).
    root: Option<PathBuf>,
    /// Runs QEMU and tracks every VM's state.
    pub supervisor: Supervisor,
    /// Serial output followers, for `serial_tail`.
    pub serial: crate::serial::SerialFollowers,
    /// Interactive serial terminals, for `terminal_attach`.
    pub terminals: crate::terminal::SerialTerminals,
    /// Whether quitting was approved while VMs run.
    pub quit: crate::quit::QuitGate,
}

impl AppState {
    /// State for a library at `root` instead of the default location.
    pub fn with_root(root: impl Into<PathBuf>) -> AppState {
        AppState {
            root: Some(root.into()),
            ..AppState::default()
        }
    }

    /// Runs `f` with the library on a blocking-pool thread, so the UI thread and the
    /// async runtime never wait on disk or `qemu-img`.
    pub async fn run<T, F>(&self, f: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(&Library) -> Result<T> + Send + 'static,
    {
        let state = self.clone();
        tauri::async_runtime::spawn_blocking(move || state.run_blocking(f))
            .await
            .map_err(|e| Error::Busy(format!("A background task failed: {e}")))?
    }

    /// Opens the library again on next use (its folder moved).
    pub fn reopen_library(&self) {
        *self.library.lock().unwrap_or_else(|p| p.into_inner()) = None;
    }

    /// Runs `f` with the library on the current thread, holding the lock.
    pub fn run_blocking<T>(&self, f: impl FnOnce(&Library) -> Result<T>) -> Result<T> {
        let mut guard = self
            .library
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if guard.is_none() {
            let lib = match &self.root {
                Some(root) => Library::open(root.clone())?,
                None => Library::open(crate::prefs::library_dir()?)?,
            };
            *guard = Some(lib);
        }
        f(guard.as_ref().expect("set above"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_library_lazily_and_runs_off_thread() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("VMs");
        let state = AppState::with_root(&root);
        assert!(!root.exists());
        let ui_thread = std::thread::current().id();
        let (dir, thread) = tauri::async_runtime::block_on(
            state.run(|lib| Ok((lib.root().to_path_buf(), std::thread::current().id()))),
        )
        .unwrap();
        assert_eq!(dir, root);
        assert!(root.is_dir());
        assert_ne!(thread, ui_thread);
    }

    #[test]
    fn errors_pass_through() {
        let tmp = tempfile::tempdir().unwrap();
        let state = AppState::with_root(tmp.path());
        let r: Result<()> =
            tauri::async_runtime::block_on(state.run(|_| Err(Error::NotFound("x".into()))));
        assert!(matches!(r, Err(Error::NotFound(_))));
    }
}
