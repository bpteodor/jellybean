//! IPC commands for VM snapshots.

use jellybean_core::snapshot::{eligibility, SnapshotEligibility};
use jellybean_core::Result;
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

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
