//! Extra windows: one settings window per VM.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

use jellybean_core::{Error, Result};

use crate::state::AppState;

/// Label prefix of settings windows; the rest of the label is the VM id. The UI reads its
/// own label to know which VM to edit (see `ui/src/platform.ts`).
pub const SETTINGS_PREFIX: &str = "settings-";

/// Label of the settings window of VM `id`.
pub fn settings_label(id: Uuid) -> String {
    format!("{SETTINGS_PREFIX}{id}")
}

/// Title of the settings window of VM `name`.
pub fn settings_title(name: &str) -> String {
    format!("{name} — Settings")
}

/// Opens the settings window of VM `id`, or brings it to the front when it is open.
#[tauri::command]
pub async fn open_vm_settings(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    id: Uuid,
) -> Result<()> {
    let label = settings_label(id);
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.unminimize();
        let _ = window.show();
        return window
            .set_focus()
            .map_err(|e| Error::Busy(format!("Could not show the settings window: {e}")));
    }
    let name = state
        .run(move |lib| lib.get(id))
        .await?
        .config
        .map(|c| c.name)
        .unwrap_or_else(|| "VM".into());
    // Windows must be created off the main thread's event handler: a command is fine.
    WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title(settings_title(&name))
        .inner_size(860.0, 620.0)
        .min_inner_size(680.0, 480.0)
        .build()
        .map(|_| ())
        .map_err(|e| Error::Busy(format!("Could not open the settings window: {e}")))
}

/// Closes the settings window of VM `id`, if open (e.g. after the VM was deleted).
pub fn close_vm_settings(app: &AppHandle, id: Uuid) {
    if let Some(window) = app.get_webview_window(&settings_label(id)) {
        let _ = window.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_carry_the_vm_id() {
        let id = Uuid::nil();
        assert_eq!(
            settings_label(id),
            "settings-00000000-0000-0000-0000-000000000000"
        );
        // Tauri allows only alphanumerics and `-/:_` in labels.
        assert!(settings_label(Uuid::new_v4())
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-/:_".contains(c)));
        assert_eq!(settings_title("Alpine"), "Alpine — Settings");
    }
}
