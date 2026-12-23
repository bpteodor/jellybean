//! Shared app state, managed by Tauri.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use jellybean_core::runner::Supervisor;
use jellybean_core::{Error, Library, Result};
use uuid::Uuid;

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
    /// VMs an export reads right now, with what is happening ("being exported"):
    /// they can't start or be deleted meanwhile.
    busy: Arc<Mutex<HashMap<Uuid, &'static str>>>,
}

/// Marks a VM busy while alive (see [`AppState::mark_busy`]).
pub struct BusyGuard {
    busy: Arc<Mutex<HashMap<Uuid, &'static str>>>,
    id: Uuid,
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.busy
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&self.id);
    }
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

    /// Marks VM `id` busy with `what` (e.g. "being exported") until the guard drops.
    /// Fails if it is busy already.
    pub fn mark_busy(&self, id: Uuid, what: &'static str) -> Result<BusyGuard> {
        let mut busy = self.busy.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(already) = busy.get(&id) {
            return Err(Error::Busy(format!(
                "This VM is {already}. Wait until that finishes."
            )));
        }
        busy.insert(id, what);
        Ok(BusyGuard {
            busy: self.busy.clone(),
            id,
        })
    }

    /// Errors if VM `id` is busy (see [`AppState::mark_busy`]).
    pub fn check_not_busy(&self, id: Uuid) -> Result<()> {
        match self.busy.lock().unwrap_or_else(|p| p.into_inner()).get(&id) {
            Some(what) => Err(Error::Busy(format!(
                "This VM is {what}. Wait until that finishes."
            ))),
            None => Ok(()),
        }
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
                None => Library::open(crate::prefs::library_dir()?)?
                    .with_external(crate::prefs::current().external_vms),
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
    fn busy_vms_until_the_guard_drops() {
        let state = AppState::default();
        let id = Uuid::new_v4();
        state.check_not_busy(id).unwrap();
        let guard = state.mark_busy(id, "being exported").unwrap();
        let e = state.check_not_busy(id).unwrap_err();
        assert!(e.to_string().contains("being exported"), "{e}");
        assert!(state.mark_busy(id, "being exported").is_err());
        drop(guard);
        state.check_not_busy(id).unwrap();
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
