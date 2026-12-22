//! Talks to a real `qemu-system-aarch64 -machine none`. Skipped when QEMU is not installed.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use jellybean_qmp::{Qmp, CONNECT_TIMEOUT};

fn find_qemu() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(["/opt/homebrew/bin".into(), "/usr/local/bin".into()])
        .map(|d| d.join("qemu-system-aarch64"))
        .find(|p| p.is_file())
}

#[tokio::test]
async fn real_qemu_machine_none() {
    let Some(qemu) = find_qemu() else {
        eprintln!("skipped: qemu-system-aarch64 not found");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    let mut child = Command::new(qemu)
        .args(["-machine", "none", "-nodefaults", "-display", "none", "-S"])
        .args(["-qmp", "unix:qmp.sock,server=on,wait=off"])
        .current_dir(tmp.path())
        .stdin(Stdio::null())
        .spawn()
        .unwrap();

    // QEMU creates the socket after start-up: connect() retries until it does.
    let qmp = Qmp::connect(&tmp.path().join("qmp.sock"), CONNECT_TIMEOUT)
        .await
        .unwrap();
    assert!(qmp.greeting().major >= 8);
    let mut events = qmp.events();

    let status = qmp.query_status().await.unwrap();
    assert!(!status.running);
    assert_eq!(status.status, "prelaunch");

    qmp.cont().await.unwrap();
    let ev = tokio::time::timeout(Duration::from_secs(5), events.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ev.name, "RESUME");
    assert!(qmp.query_status().await.unwrap().running);

    qmp.stop().await.unwrap();
    assert_eq!(events.recv().await.unwrap().name, "STOP");

    let err = qmp
        .execute("eject", Some(serde_json::json!({ "id": "nope" })))
        .await
        .unwrap_err();
    assert!(
        matches!(err, jellybean_qmp::QmpError::Command { .. }),
        "{err}"
    );

    qmp.quit().await.unwrap();
    let status = child.wait().unwrap();
    assert!(status.success(), "{status:?}");
    // The event stream ends with the connection.
    loop {
        match tokio::time::timeout(Duration::from_secs(5), events.recv())
            .await
            .unwrap()
        {
            Ok(_) => continue,
            Err(e) => {
                assert!(matches!(
                    e,
                    tokio::sync::broadcast::error::RecvError::Closed
                ));
                break;
            }
        }
    }
}
