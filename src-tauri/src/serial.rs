//! Streaming a VM's serial output to the UI.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jellybean_core::qemu::SERIAL_LOG;
use jellybean_core::runner::SerialTail;
use jellybean_core::Result;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, State};
use tauri_specta::Event;
use uuid::Uuid;

use crate::state::AppState;

/// How often the serial log is checked for new output.
pub const POLL: Duration = Duration::from_millis(100);

/// New serial output of a VM. Sent to the UI as the `vm-serial` event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type, Event)]
#[tauri_specta(event_name = "vm-serial")]
pub struct VmSerial {
    pub id: Uuid,
    pub chunk: String,
    /// The log started over (the VM booted again): clear what is shown first.
    pub reset: bool,
}

/// The running serial followers, one per VM at most.
#[derive(Clone, Default)]
pub struct SerialFollowers(Arc<Mutex<HashMap<Uuid, JoinHandle<()>>>>);

impl SerialFollowers {
    /// Follows `tail` for VM `id`, replacing an earlier follower of that VM.
    pub fn start(&self, id: Uuid, mut tail: SerialTail, emit: impl Fn(VmSerial) + Send + 'static) {
        let task = tauri::async_runtime::spawn(async move {
            let mut tick = tokio::time::interval(POLL);
            loop {
                tick.tick().await;
                if let Ok(Some(c)) = tail.read_new() {
                    emit(VmSerial {
                        id,
                        chunk: c.text,
                        reset: c.reset,
                    });
                }
            }
        });
        if let Some(old) = self.lock().insert(id, task) {
            old.abort();
        }
    }

    /// Stops following VM `id`.
    pub fn stop(&self, id: Uuid) {
        if let Some(task) = self.lock().remove(&id) {
            task.abort();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Uuid, JoinHandle<()>>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// Streams the VM's `run/serial.log` as `vm-serial` events: first up to 64 KiB of what
/// is there, then new output as QEMU writes it, across reboots, until `serial_untail`.
/// Calling it again starts over with the backlog.
#[tauri::command]
pub async fn serial_tail(app: AppHandle, state: State<'_, AppState>, id: Uuid) -> Result<()> {
    let bundle = state.run(move |lib| lib.find(id)).await?;
    let tail = SerialTail::new(bundle.dir.join(SERIAL_LOG));
    state.serial.start(id, tail, move |e| {
        let _ = e.emit(&app);
    });
    Ok(())
}

/// Stops streaming the VM's serial output.
#[tauri::command]
pub fn serial_untail(state: State<'_, AppState>, id: Uuid) {
    state.serial.stop(id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn append(path: &std::path::Path, text: &str) {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        f.write_all(text.as_bytes()).unwrap();
    }

    #[test]
    fn follows_until_stopped() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("serial.log");
        append(&log, "old\n");
        let seen = Arc::new(Mutex::new(String::new()));
        let followers = SerialFollowers::default();
        let id = Uuid::new_v4();
        let sink = seen.clone();
        let wait_for = |want: &str| {
            for _ in 0..100 {
                if seen.lock().unwrap().as_str() == want {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("wanted {want:?}, got {:?}", seen.lock().unwrap());
        };
        followers.start(id, SerialTail::new(&log), move |e| {
            assert_eq!(e.id, id);
            sink.lock().unwrap().push_str(&e.chunk);
        });
        wait_for("old\n");
        append(&log, "login: ");
        wait_for("old\nlogin: ");
        followers.stop(id);
        std::thread::sleep(POLL * 2);
        append(&log, "more");
        std::thread::sleep(POLL * 3);
        assert_eq!(seen.lock().unwrap().as_str(), "old\nlogin: ");
    }
}
