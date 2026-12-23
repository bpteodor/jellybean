//! IPC commands for the Preferences window, and the preferences every other part of
//! the app reads ([`current`]).

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

use jellybean_core::library::{move_library as move_bundles, plan_move};
use jellybean_core::prefs::Preferences;
use jellybean_core::{paths, Error, Result};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::state::AppState;
use crate::vms::{limits_for, tools, OpProgress};

/// The preferences changed: every window applies them (the theme, mostly).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
pub struct PreferencesChanged {
    pub prefs: Preferences,
}

/// What moving the library would do, for the confirmation.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct LibraryMovePlan {
    pub vms: u32,
    #[specta(type = f64)]
    pub bytes: u64,
    /// Same disk: the move is instant. Otherwise every VM is copied.
    pub same_volume: bool,
}

fn store() -> &'static RwLock<Preferences> {
    static PREFS: OnceLock<RwLock<Preferences>> = OnceLock::new();
    PREFS.get_or_init(|| {
        // Tests never read the user's own preferences.
        let prefs = if cfg!(test) {
            Preferences::default()
        } else {
            load()
        };
        RwLock::new(prefs)
    })
}

fn load() -> Preferences {
    let Some(path) = paths::preferences_file() else {
        return Preferences::default();
    };
    Preferences::load(&path).unwrap_or_else(|e| {
        eprintln!("Using default preferences: {e}");
        Preferences::default()
    })
}

/// The preferences in force.
pub fn current() -> Preferences {
    store().read().unwrap_or_else(|p| p.into_inner()).clone()
}

/// Replaces the preferences and writes them to disk (not in tests).
pub(crate) fn replace(prefs: Preferences) -> Result<()> {
    if !cfg!(test) {
        if let Some(path) = paths::preferences_file() {
            prefs.save(&path)?;
        }
    }
    *store().write().unwrap_or_else(|p| p.into_inner()) = prefs;
    Ok(())
}

/// The library folder in use.
pub fn library_dir() -> Result<PathBuf> {
    current()
        .library_dir()
        .ok_or_else(|| Error::NotFound("No home directory to put the VM library in.".into()))
}

#[tauri::command]
pub fn get_preferences() -> Preferences {
    current()
}

/// The default library folder, for "Move back to the default".
#[tauri::command]
pub fn default_library_dir() -> Option<PathBuf> {
    paths::default_library_dir()
}

/// Checks and saves `prefs`. The library folder only changes through
/// [`move_library`], so the one given here is ignored.
#[tauri::command]
pub async fn set_preferences(app: AppHandle, prefs: Preferences) -> Result<Preferences> {
    let mut prefs = prefs;
    // Changed only by their own commands.
    let now = current();
    prefs.library_dir = now.library_dir;
    prefs.external_vms = now.external_vms;
    let root = library_dir()?;
    prefs.validate(limits_for(&root))?;
    replace(prefs.clone())?;
    let _ = PreferencesChanged {
        prefs: prefs.clone(),
    }
    .emit(&app);
    Ok(prefs)
}

/// What moving the library to `to` would do (errors say why it can't).
#[tauri::command]
pub async fn plan_library_move(to: PathBuf) -> Result<LibraryMovePlan> {
    tauri::async_runtime::spawn_blocking(move || {
        let from = library_dir()?;
        let plan = plan_move(&from, &to)?;
        Ok(LibraryMovePlan {
            vms: plan.bundles.len() as u32,
            bytes: plan.bytes,
            same_volume: same_volume(&from, &to),
        })
    })
    .await
    .map_err(|e| Error::Busy(format!("A background task failed: {e}")))?
}

/// Moves every VM to `to` and makes it the library. The VMs must be stopped. Sends
/// `op-progress` for `op_id`.
#[tauri::command]
pub async fn move_library(
    app: AppHandle,
    state: State<'_, AppState>,
    op_id: String,
    to: PathBuf,
) -> Result<Preferences> {
    if !state.supervisor.active_ids().is_empty() {
        return Err(Error::Busy(
            "Shut down every VM before moving the library.".into(),
        ));
    }
    let from = library_dir()?;
    let target = to.clone();
    // Holding the library lock keeps every other library change out meanwhile.
    state
        .run(move |_| {
            let img = tools().qemu_img;
            let mut last = -1.0_f64;
            move_bundles(&from, &target, img.as_ref(), &mut |percent| {
                if percent >= last + 1.0 || percent >= 100.0 {
                    last = percent;
                    let _ = OpProgress {
                        op_id: op_id.clone(),
                        percent: percent as f32,
                    }
                    .emit(&app);
                }
            })
        })
        .await?;
    let mut prefs = current();
    // Back in the default folder: store nothing, so it follows the default.
    prefs.library_dir = (Some(&to) != paths::default_library_dir().as_ref()).then_some(to);
    replace(prefs.clone())?;
    state.reopen_library();
    Ok(prefs)
}

/// Whether `to` (or its nearest existing parent) is on the same volume as `from`.
fn same_volume(from: &Path, to: &Path) -> bool {
    let Ok(a) = std::fs::metadata(from) else {
        return false;
    };
    let mut p = Some(to);
    while let Some(dir) = p {
        if let Ok(b) = std::fs::metadata(dir) {
            return a.dev() == b.dev();
        }
        p = dir.parent();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_volume_walks_up_to_an_existing_parent() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(same_volume(tmp.path(), &tmp.path().join("not/yet/there")));
    }

    #[test]
    fn tests_start_from_the_defaults() {
        assert_eq!(get_preferences().theme, Preferences::default().theme);
    }
}
