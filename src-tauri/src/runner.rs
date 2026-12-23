//! Running VMs: the app's side of the QEMU supervisor.

use std::time::Duration;

use jellybean_core::config::VmConfig;
use jellybean_core::host::HostInfo;
use jellybean_core::library::Bundle;
use jellybean_core::qemu::{build_args, pick_accel, AccelChoice, LaunchContext};
use jellybean_core::runner::{
    lock, ports::allocate as console_ports, LaunchSpec, ShutdownOutcome, Supervisor, VmState,
    VmStateEvent, SHUTDOWN_TIMEOUT,
};
use jellybean_core::{Error, Result};
use serde::Serialize;
use specta::Type;
use tauri::State;
use tauri_specta::Event;
use tokio::sync::broadcast;
use uuid::Uuid;

use crate::state::AppState;

/// A VM's run state changed. Sent to the UI as the `vm-state` event.
#[derive(Debug, Clone, PartialEq, Serialize, Type, Event)]
#[tauri_specta(event_name = "vm-state")]
pub struct VmStateChanged {
    pub id: Uuid,
    pub state: VmState,
    /// How the VM runs (absent while it is stopped and never ran in this session).
    pub accel: Option<AccelChoice>,
}

impl From<VmStateEvent> for VmStateChanged {
    fn from(e: VmStateEvent) -> Self {
        VmStateChanged {
            id: e.id,
            state: e.state,
            accel: e.accel,
        }
    }
}

/// The state of every VM that ran (or was adopted) in this session, for the UI's first
/// load. VMs not listed are Stopped. Changes then arrive as `vm-state` events.
#[tauri::command]
pub fn get_vm_states(state: State<'_, AppState>) -> Vec<VmStateChanged> {
    state
        .supervisor
        .states()
        .into_iter()
        .map(VmStateChanged::from)
        .collect()
}

/// Passes every state change from `rx` to `emit` until the supervisor is gone. If
/// events were missed (a slow receiver), it re-sends every VM's current state.
pub async fn forward_states(
    sup: Supervisor,
    mut rx: broadcast::Receiver<VmStateEvent>,
    emit: impl Fn(VmStateChanged),
) {
    loop {
        match rx.recv().await {
            Ok(ev) => emit(ev.into()),
            Err(broadcast::error::RecvError::Lagged(_)) => {
                for ev in sup.states() {
                    emit(ev.into());
                }
            }
            Err(broadcast::error::RecvError::Closed) => return,
        }
    }
}

/// Starts the VM's QEMU. It is Starting until QMP answers; later states arrive as events.
/// A VM with a screen gets its console window opened (or brought to the front).
#[tauri::command]
pub async fn start_vm(app: tauri::AppHandle, state: State<'_, AppState>, id: Uuid) -> Result<()> {
    if start(&state, id).await? {
        if let Err(e) = crate::windows::open_console(&app, &state, id).await {
            eprintln!("Could not open the console of {id}: {e}");
        }
    }
    Ok(())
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

/// Saves the VM's screen as a PNG file at `path` (from a save dialog).
#[tauri::command]
pub async fn screenshot_vm(state: State<'_, AppState>, id: Uuid, path: String) -> Result<()> {
    let path = std::path::PathBuf::from(path);
    if !path.is_absolute() {
        return Err(Error::InvalidConfig(
            "The screenshot needs a full path.".into(),
        ));
    }
    state.supervisor.screenshot(id, &path).await
}

/// Starts the VM; true when it serves a screen.
async fn start(state: &AppState, id: Uuid) -> Result<bool> {
    let bundle = state.run(move |lib| lib.find(id)).await?;
    let host = detect_host().await?;
    let spec = LaunchSpec::from_host(&host, bundle.config.arch)?;
    state.supervisor.start(&bundle, &spec)?;
    Ok(state.supervisor.console(id).is_some())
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

/// The QEMU command a VM would start with.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct CommandPreview {
    /// The `qemu-system-*` binary.
    pub binary: String,
    /// Its arguments, exactly as they would be passed (no shell involved).
    pub args: Vec<String>,
    /// How the VM would run on this Mac.
    pub accel: AccelChoice,
}

/// A dry run of the launch: the command `config` would start with — the settings as edited,
/// unsaved changes included. Nothing is started or written.
#[tauri::command]
pub async fn qemu_command_preview(
    state: State<'_, AppState>,
    config: VmConfig,
) -> Result<CommandPreview> {
    let id = config.id;
    let dir = state.run(move |lib| Ok(lib.find(id)?.dir)).await?;
    let host = detect_host().await?;
    preview(&config, &dir, &LaunchSpec::from_host(&host, config.arch)?)
}

fn preview(config: &VmConfig, dir: &std::path::Path, spec: &LaunchSpec) -> Result<CommandPreview> {
    let accel = pick_accel(
        config.arch,
        spec.host_arch,
        &spec.accelerators,
        config.system.accel_pref,
    )?;
    let args = build_args(
        config,
        &LaunchContext {
            bundle_dir: dir,
            accel: accel.clone(),
            firmware: &spec.firmware,
            extra_args: &spec.extra_args,
            // What a start right now would get.
            console: if config.display.vnc {
                Some(console_ports(&[])?)
            } else {
                None
            },
        },
    )?;
    Ok(CommandPreview {
        binary: spec.binary.display().to_string(),
        args,
        accel,
    })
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
pub(crate) mod tests {
    use super::*;

    /// A BIOS x86 VM in `root` and a launch spec whose "QEMU" is a shell `script`.
    pub(crate) fn fake_launch(root: &std::path::Path, script: &str) -> (Bundle, LaunchSpec) {
        use std::os::unix::fs::PermissionsExt;
        let bin = root.join("qemu-system-x86_64");
        std::fs::write(&bin, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config = jellybean_core::config::preset(
            jellybean_core::Arch::X86_64,
            jellybean_core::OsKind::Linux,
        );
        config.system.firmware = jellybean_core::config::Firmware::Bios;
        config.drives.clear();
        let bundle = Bundle::create(root, &config).unwrap();
        let spec = LaunchSpec {
            binary: bin,
            host_arch: None,
            accelerators: vec![jellybean_core::host::Accel::Tcg],
            firmware: jellybean_core::host::FirmwareInfo::default(),
            extra_args: String::new(),
        };
        (bundle, spec)
    }

    #[test]
    fn previews_the_command_without_starting() {
        let tmp = tempfile::tempdir().unwrap();
        let (bundle, spec) = fake_launch(tmp.path(), "exit 0");
        let mut edited = bundle.config.clone();
        edited.system.cores = 3;
        let p = preview(&edited, &bundle.dir, &spec).unwrap();
        assert!(p.binary.ends_with("qemu-system-x86_64"));
        let smp = p.args.iter().position(|a| a == "-smp").unwrap();
        assert!(p.args[smp + 1].starts_with('3'), "{:?}", p.args);
        assert!(!bundle.dir.join("logs").read_dir().unwrap().any(|_| true));
        // A config that can't start says why.
        edited.system.accel_pref = jellybean_core::config::AccelPref::Native;
        assert!(preview(&edited, &bundle.dir, &spec).is_err());
    }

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
    fn state_changes_are_forwarded() {
        use std::sync::{Arc, Mutex};

        let tmp = tempfile::tempdir().unwrap();
        let (bundle, spec) = fake_launch(tmp.path(), "exit 0");
        let config = bundle.config.clone();
        let seen = Arc::new(Mutex::new(Vec::new()));
        tauri::async_runtime::block_on(async {
            let sup = Supervisor::new();
            let sink = seen.clone();
            tauri::async_runtime::spawn(forward_states(sup.clone(), sup.subscribe(), move |e| {
                sink.lock().unwrap().push(e)
            }));
            sup.start(&bundle, &spec).unwrap();
            for _ in 0..250 {
                if seen.lock().unwrap().len() == 2 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        });
        let seen = seen.lock().unwrap();
        let states: Vec<_> = seen.iter().map(|e| e.state.clone()).collect();
        assert_eq!(states, [VmState::Starting, VmState::Stopped]);
        assert!(seen.iter().all(|e| e.id == config.id));
        assert_eq!(
            seen[1].accel.as_ref().unwrap().accel,
            jellybean_core::host::Accel::Tcg
        );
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
