//! Quitting while VMs run: warn, and by default leave them running in the background.
//! Shutting them all down and cancelling are the other answers.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use std::time::Duration;

use jellybean_core::prefs::QuitAction;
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
    /// as Yes / No / Cancel; Yes is the default button (Keep Running).
    pub fn from_result(r: &MessageDialogResult) -> Choice {
        match r {
            MessageDialogResult::Yes | MessageDialogResult::Ok => Choice::KeepRunning,
            MessageDialogResult::No => Choice::ShutDown,
            MessageDialogResult::Custom(label) if label == SHUT_DOWN => Choice::ShutDown,
            MessageDialogResult::Custom(label) if label == KEEP_RUNNING => Choice::KeepRunning,
            _ => Choice::Cancel,
        }
    }
}

/// The question for `running` VMs; `timeout` is how long a shutdown waits.
pub fn message(running: usize, timeout: Duration) -> String {
    let what = if running == 1 {
        "A virtual machine is still running.".to_string()
    } else {
        format!("{running} virtual machines are still running.")
    };
    format!(
        "{what}\n\nKeep Running quits Jellybean and leaves them running in the background; \
         Jellybean reconnects to them when it opens again. Shut Down asks each guest to \
         power off first (forcing it after {} s).",
        timeout.as_secs()
    )
}

/// Handles `RunEvent::ExitRequested`: lets the app exit when no VM runs or the user
/// already chose; otherwise holds the exit and does what Preferences say (ask by
/// default).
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
    let prefs = crate::prefs::current();
    if prefs.on_quit == QuitAction::KeepRunning {
        // Let this exit through: the VMs keep running.
        gate.approved.store(true, Ordering::SeqCst);
        return;
    }
    api.prevent_exit();
    if gate.asking.swap(true, Ordering::SeqCst) {
        return;
    }
    let timeout = prefs.shutdown_timeout();
    let app = app.clone();
    if prefs.on_quit == QuitAction::ShutDown {
        shut_down_and_exit(app, gate, timeout);
        return;
    }
    app.dialog()
        .message(message(running, timeout))
        .title("Quit Jellybean?")
        .kind(MessageDialogKind::Warning)
        // The first button is the default: keep the VMs running.
        .buttons(MessageDialogButtons::YesNoCancelCustom(
            KEEP_RUNNING.into(),
            SHUT_DOWN.into(),
            CANCEL.into(),
        ))
        .show_with_result(move |r| match Choice::from_result(&r) {
            Choice::Cancel => gate.asking.store(false, Ordering::SeqCst),
            Choice::KeepRunning => {
                gate.approved.store(true, Ordering::SeqCst);
                app.exit(0);
            }
            Choice::ShutDown => shut_down_and_exit(app, gate, timeout),
        });
}

/// Shuts every VM down (forcing those that take longer than `timeout`), then exits.
fn shut_down_and_exit(app: AppHandle, gate: QuitGate, timeout: Duration) {
    let supervisor = app.state::<AppState>().supervisor.clone();
    tauri::async_runtime::spawn(async move {
        supervisor.stop_all(timeout).await;
        gate.approved.store(true, Ordering::SeqCst);
        app.exit(0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_results_map_to_choices() {
        use MessageDialogResult as R;
        // Yes = the default button = Keep Running.
        assert_eq!(Choice::from_result(&R::Yes), Choice::KeepRunning);
        assert_eq!(Choice::from_result(&R::Ok), Choice::KeepRunning);
        assert_eq!(Choice::from_result(&R::No), Choice::ShutDown);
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
        let t = Duration::from_secs(60);
        assert!(message(1, t).starts_with("A virtual machine is still running."));
        assert!(message(3, t).starts_with("3 virtual machines are still running."));
        assert!(message(2, t).contains("60 s"));
        assert!(message(2, Duration::from_secs(15)).contains("15 s"));
        assert!(message(1, t).contains("Keep Running quits Jellybean and leaves them running"));
    }
}
