//! Running VMs: the app's side of the QEMU supervisor.

use jellybean_core::host::HostInfo;
use jellybean_core::library::Bundle;
use jellybean_core::qemu::{pick_accel, AccelChoice};
use jellybean_core::runner::lock;
use jellybean_core::{Error, Result};
use uuid::Uuid;

use crate::state::AppState;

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
    let host = tauri::async_runtime::spawn_blocking(crate::commands::detect_host)
        .await
        .map_err(|e| Error::Qemu(format!("host detection failed: {e}")))?;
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
