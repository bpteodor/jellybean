//! Running VMs: the app's side of the QEMU supervisor.

use jellybean_core::host::HostInfo;
use jellybean_core::library::Bundle;
use jellybean_core::qemu::{pick_accel, AccelChoice};
use std::time::Duration;

use jellybean_core::runner::{lock, LaunchSpec, ShutdownOutcome, SHUTDOWN_TIMEOUT};
use jellybean_core::{Error, Result};
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

/// Starts the VM's QEMU. It is Starting until QMP answers; later states arrive as events.
#[tauri::command]
pub async fn start_vm(state: State<'_, AppState>, id: Uuid) -> Result<()> {
    start(&state, id).await
}

/// Force-stops the VM: QMP `quit`, then SIGKILL after 5 s.
#[tauri::command]
pub async fn kill_vm(state: State<'_, AppState>, id: Uuid) -> Result<()> {
    state.supervisor.kill(id).await
}

/// Asks the guest to power off and waits up to `timeout_secs` (default 60) for QEMU to
/// exit. `timed_out` means the guest still runs: the UI offers a force stop.
#[tauri::command]
pub async fn shutdown_vm(
    state: State<'_, AppState>,
    id: Uuid,
    timeout_secs: Option<u32>,
) -> Result<ShutdownOutcome> {
    let timeout = timeout_secs.map_or(SHUTDOWN_TIMEOUT, |s| Duration::from_secs(s.into()));
    state.supervisor.shutdown(id, timeout).await
}

/// Pauses the VM. Its state changes when QEMU confirms (a `vm-state` event).
#[tauri::command]
pub async fn pause_vm(state: State<'_, AppState>, id: Uuid) -> Result<()> {
    state.supervisor.pause(id).await
}

/// Resumes a paused VM.
#[tauri::command]
pub async fn resume_vm(state: State<'_, AppState>, id: Uuid) -> Result<()> {
    state.supervisor.resume(id).await
}

/// Resets the VM like a hardware reset button.
#[tauri::command]
pub async fn reset_vm(state: State<'_, AppState>, id: Uuid) -> Result<()> {
    state.supervisor.reset(id).await
}

async fn start(state: &AppState, id: Uuid) -> Result<()> {
    let bundle = state.run(move |lib| lib.find(id)).await?;
    let host = detect_host().await?;
    let spec = LaunchSpec::from_host(&host, bundle.config.arch)?;
    state.supervisor.start(&bundle, &spec)?;
    Ok(())
}

async fn detect_host() -> Result<HostInfo> {
    tauri::async_runtime::spawn_blocking(crate::commands::detect_host)
        .await
        .map_err(|e| Error::Qemu(format!("host detection failed: {e}")))
}

/// Re-attaches every VM whose QEMU outlived an earlier session of the app (its
/// `run/qemu.pid` names a live QEMU). They show as Running or Paused once QMP answers.
/// Returns the ids of the adopted VMs.
pub async fn adopt_orphans(state: &AppState) -> Result<Vec<Uuid>> {
    let orphans: Vec<Bundle> = state
        .run(|lib| {
            Ok(lib
                .list()?
                .into_iter()
                .filter_map(|e| {
                    let config = e.config?;
                    lock::live_qemu_pid(&e.path).map(|_| Bundle {
                        dir: e.path,
                        config,
                    })
                })
                .collect())
        })
        .await?;
    if orphans.is_empty() {
        return Ok(Vec::new());
    }
    // Probing QEMU is slow, so only done when there is something to adopt.
    let host = detect_host().await?;
    Ok(orphans
        .iter()
        .filter(|b| state.supervisor.adopt(b, accel_guess(&host, b)))
        .map(|b| b.config.id)
        .collect())
}

/// How an adopted VM most likely runs: what the app would choose today.
fn accel_guess(host: &HostInfo, bundle: &Bundle) -> Option<AccelChoice> {
    let vm = &bundle.config;
    let guest = host.guests.iter().find(|g| g.arch == vm.arch)?;
    pick_accel(
        vm.arch,
        host.host_arch,
        &guest.accelerators,
        vm.system.accel_pref,
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_vms_are_not_found() {
        let tmp = tempfile::tempdir().unwrap();
        let state = AppState::with_root(tmp.path());
        let id = Uuid::new_v4();
        let r = tauri::async_runtime::block_on(start(&state, id));
        assert!(matches!(r, Err(Error::NotFound(_))), "{r:?}");
        let r = tauri::async_runtime::block_on(state.supervisor.kill(id));
        assert!(matches!(r, Err(Error::NotFound(_))), "{r:?}");
        let r = tauri::async_runtime::block_on(state.supervisor.shutdown(id, SHUTDOWN_TIMEOUT));
        assert!(matches!(r, Err(Error::NotFound(_))), "{r:?}");
    }

    #[test]
    fn nothing_to_adopt_in_an_empty_library() {
        let tmp = tempfile::tempdir().unwrap();
        let state = AppState::with_root(tmp.path());
        let ids = tauri::async_runtime::block_on(adopt_orphans(&state)).unwrap();
        assert!(ids.is_empty());
    }

    #[test]
    fn a_stale_pid_file_is_not_adopted() {
        let tmp = tempfile::tempdir().unwrap();
        let state = AppState::with_root(tmp.path());
        let config = jellybean_core::config::preset(
            jellybean_core::Arch::Aarch64,
            jellybean_core::OsKind::Other,
        );
        let bundle = Bundle::create(tmp.path(), &config).unwrap();
        std::fs::create_dir_all(bundle.dir.join("run")).unwrap();
        // A pid that is surely not QEMU: this test process.
        std::fs::write(
            bundle.dir.join(jellybean_core::qemu::PIDFILE),
            std::process::id().to_string(),
        )
        .unwrap();
        let ids = tauri::async_runtime::block_on(adopt_orphans(&state)).unwrap();
        assert!(ids.is_empty());
        assert_eq!(
            state.supervisor.state(config.id),
            jellybean_core::runner::VmState::Stopped
        );
    }
}
