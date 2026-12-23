//! Extra windows: one settings window and one console window per VM.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

use jellybean_core::runner::ConsoleAccess;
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

/// Label prefix of console windows; the rest of the label is the VM id.
pub const CONSOLE_PREFIX: &str = "console-";

/// Label of the console window of VM `id`.
pub fn console_label(id: Uuid) -> String {
    format!("{CONSOLE_PREFIX}{id}")
}

/// Title of the console window of VM `name`.
pub fn console_title(name: &str) -> String {
    format!("{name} — Jellybean")
}

/// Brings an open window to the front. False when no window has that label.
fn raise(app: &AppHandle, label: &str) -> Result<bool> {
    let Some(window) = app.get_webview_window(label) else {
        return Ok(false);
    };
    let _ = window.unminimize();
    let _ = window.show();
    window
        .set_focus()
        .map(|_| true)
        .map_err(|e| Error::Busy(format!("Could not show the window: {e}")))
}

/// Opens the console window of VM `id` (its screen), or brings it to the front.
/// It opens for a stopped VM too and shows the screen once the VM runs.
#[tauri::command]
pub async fn open_vm_console(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    id: Uuid,
) -> Result<()> {
    open_console(&app, &state, id).await
}

pub async fn open_console(app: &AppHandle, state: &AppState, id: Uuid) -> Result<()> {
    let label = console_label(id);
    if raise(app, &label)? {
        return Ok(());
    }
    let name = state
        .run(move |lib| lib.get(id))
        .await?
        .config
        .map(|c| c.name)
        .unwrap_or_else(|| "VM".into());
    let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title(console_title(&name))
        .inner_size(1024.0, 812.0)
        .min_inner_size(480.0, 360.0);
    // The UI draws its own title bar, tinted with the architecture colour; the
    // traffic lights sit on it.
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(14.0, 20.0));
    builder
        .build()
        .map(|_| ())
        .map_err(|e| Error::Busy(format!("Could not open the console window: {e}")))
}

/// The WebSocket port and this boot's password of VM `id`'s screen; `None` until the
/// VM runs with its screen ready. Only the VM's own console window gets it.
#[tauri::command]
pub fn console_access(
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppState>,
    id: Uuid,
) -> Result<Option<ConsoleAccess>> {
    if window.label() != console_label(id) {
        return Err(Error::Busy(
            "Only the VM's console window can open its screen.".into(),
        ));
    }
    Ok(state.supervisor.console_access(id))
}

/// Opens the settings window of VM `id`, or brings it to the front when it is open.
#[tauri::command]
pub async fn open_vm_settings(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
    id: Uuid,
) -> Result<()> {
    let label = settings_label(id);
    if raise(&app, &label)? {
        return Ok(());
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

/// Closes the settings and console windows of VM `id`, if open (after it was deleted).
pub fn close_vm_windows(app: &AppHandle, id: Uuid) {
    for label in [settings_label(id), console_label(id)] {
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.destroy();
        }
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
        assert_eq!(
            console_label(id),
            "console-00000000-0000-0000-0000-000000000000"
        );
        assert_eq!(console_title("Alpine"), "Alpine — Jellybean");
    }
}
