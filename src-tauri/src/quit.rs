//! Quitting while VMs run: ask whether to shut them down, keep them running, or cancel.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use jellybean_core::runner::SHUTDOWN_TIMEOUT;
use tauri::{AppHandle, ExitRequestApi, Manager};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

use crate::state::AppState;

const SHUT_DOWN: &str = "Shut Down";
const KEEP_RUNNING: &str = "Keep Running";
const CANCEL: &str = "Cancel";

/// Where a quit request stands.
#[derive(Clone, Default)]
pub struct QuitGate {
    /// The user chose; the next exit request goes through.
    approved: Arc<AtomicBool>,
    /// The question is on screen (or VMs are shutting down): further requests wait.
    asking: Arc<AtomicBool>,
}

/// What the user picked in the quit dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    ShutDown,
    KeepRunning,
    Cancel,
}

impl Choice {
    /// Reads the dialog result. Platforms report custom buttons either by label or
    /// as Yes / No / Cancel.
    pub fn from_result(r: &MessageDialogResult) -> Choice {
        match r {
            MessageDialogResult::Yes | MessageDialogResult::Ok => Choice::ShutDown,
            MessageDialogResult::No => Choice::KeepRunning,
            MessageDialogResult::Custom(label) if label == SHUT_DOWN => Choice::ShutDown,
            MessageDialogResult::Custom(label) if label == KEEP_RUNNING => Choice::KeepRunning,
            _ => Choice::Cancel,
        }
    }
}

/// The question for `running` VMs.
pub fn message(running: usize) -> String {
    let what = if running == 1 {
        "A virtual machine is still running.".to_string()
    } else {
        format!("{running} virtual machines are still running.")
    };
    format!(
        "{what}\n\nShut Down asks each guest to power off (forcing it after {} s). \
         Keep Running leaves them running in the background; Jellybean reconnects \
         to them when it opens again.",
        SHUTDOWN_TIMEOUT.as_secs()
    )
}

/// Handles `RunEvent::ExitRequested`: lets the app exit when no VM runs or the user
/// already chose; otherwise holds the exit and asks.
pub fn on_exit_requested(app: &AppHandle, api: &ExitRequestApi) {
    let state = app.state::<AppState>();
    let gate = state.quit.clone();
    if gate.approved.load(Ordering::SeqCst) {
        return;
    }
    let running = state.supervisor.active_ids().len();
    if running == 0 {
        return;
    }
    api.prevent_exit();
    if gate.asking.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    app.dialog()
        .message(message(running))
        .title("Quit Jellybean?")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            SHUT_DOWN.into(),
            KEEP_RUNNING.into(),
            CANCEL.into(),
        ))
        .show_with_result(move |r| match Choice::from_result(&r) {
            Choice::Cancel => gate.asking.store(false, Ordering::SeqCst),
            Choice::KeepRunning => {
                gate.approved.store(true, Ordering::SeqCst);
                app.exit(0);
            }
            Choice::ShutDown => {
                let supervisor = app.state::<AppState>().supervisor.clone();
                tauri::async_runtime::spawn(async move {
                    supervisor.stop_all(SHUTDOWN_TIMEOUT).await;
                    gate.approved.store(true, Ordering::SeqCst);
                    app.exit(0);
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_results_map_to_choices() {
        use MessageDialogResult as R;
        assert_eq!(Choice::from_result(&R::Yes), Choice::ShutDown);
        assert_eq!(Choice::from_result(&R::No), Choice::KeepRunning);
        assert_eq!(Choice::from_result(&R::Cancel), Choice::Cancel);
        assert_eq!(
            Choice::from_result(&R::Custom(SHUT_DOWN.into())),
            Choice::ShutDown
        );
        assert_eq!(
            Choice::from_result(&R::Custom(KEEP_RUNNING.into())),
            Choice::KeepRunning
        );
        assert_eq!(
            Choice::from_result(&R::Custom(CANCEL.into())),
            Choice::Cancel
        );
    }

    #[test]
    fn message_counts_vms() {
        assert!(message(1).starts_with("A virtual machine is still running."));
        assert!(message(3).starts_with("3 virtual machines are still running."));
        assert!(message(2).contains("60 s"));
    }
}
