//! IPC commands for VM snapshots. While the VM runs they are QMP jobs (memory and
//! device state included); while it is stopped `qemu-img` changes each image.

use jellybean_core::library::Bundle;
use jellybean_core::snapshot::{
    delete_offline, eligibility, list_offline, restore_offline, take_offline, SnapshotEligibility,
    VmSnapshot,
};
use jellybean_core::{Error, QemuImg, Result};
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;
use crate::vms::tools;

/// Whether the VM can take snapshots; when not, the reasons to show.
#[tauri::command]
pub async fn snapshot_eligibility(
    state: State<'_, AppState>,
    id: Uuid,
) -> Result<SnapshotEligibility> {
    state
        .run(move |lib| Ok(eligibility(&lib.find(id)?.config)))
        .await
}

/// The VM's snapshots, oldest first: from QEMU while it runs, from its images while
/// it is stopped.
#[tauri::command]
pub async fn list_snapshots(state: State<'_, AppState>, id: Uuid) -> Result<Vec<VmSnapshot>> {
    let bundle: Bundle = state.run(move |lib| lib.find(id)).await?;
    let sup = state.supervisor.clone();
    if sup.state(id).is_active() {
        return sup.snapshot_list(&bundle).await;
    }
    let img = qemu_img()?;
    tauri::async_runtime::spawn_blocking(move || list_offline(&bundle, &img))
        .await
        .map_err(|e| Error::Busy(format!("A background task failed: {e}")))?
}

/// What a snapshot command does.
#[derive(Clone, Copy)]
enum Op {
    Take,
    Restore,
    Delete,
}

/// Takes snapshot `name` of the VM, running (disks, memory and devices) or stopped
/// (disks only).
#[tauri::command]
pub async fn take_snapshot(state: State<'_, AppState>, id: Uuid, name: String) -> Result<()> {
    run(&state, id, name, Op::Take).await
}

/// Restores snapshot `name`. A running VM jumps back to it at once (it needs memory
/// state); a stopped VM gets its disks back and, if the snapshot has memory state,
/// resumes from it on the next start.
#[tauri::command]
pub async fn restore_snapshot(state: State<'_, AppState>, id: Uuid, name: String) -> Result<()> {
    run(&state, id, name, Op::Restore).await
}

/// Deletes snapshot `name` from the VM's images.
#[tauri::command]
pub async fn delete_snapshot(state: State<'_, AppState>, id: Uuid, name: String) -> Result<()> {
    run(&state, id, name, Op::Delete).await
}

async fn run(state: &AppState, id: Uuid, name: String, op: Op) -> Result<()> {
    let bundle: Bundle = state.run(move |lib| lib.find(id)).await?;
    let sup = state.supervisor.clone();
    if sup.state(id).is_active() {
        return match op {
            Op::Take => sup.snapshot_save(&bundle, &name).await,
            Op::Restore => sup.snapshot_load(&bundle, &name).await,
            Op::Delete => sup.snapshot_delete(&bundle, &name).await,
        };
    }
    let img = qemu_img()?;
    state
        .run(move |_| {
            // Started meanwhile: its QEMU holds the images.
            if sup.state(id).is_active() {
                return Err(Error::Busy("The VM started meanwhile. Try again.".into()));
            }
            match op {
                Op::Take => take_offline(&bundle, &img, &name),
                Op::Restore => restore_offline(&bundle, &img, &name),
                Op::Delete => delete_offline(&bundle, &img, &name),
            }
        })
        .await
}

fn qemu_img() -> Result<QemuImg> {
    tools().qemu_img.ok_or_else(|| {
        Error::NotFound("qemu-img was not found: install QEMU to manage snapshots.".into())
    })
}
