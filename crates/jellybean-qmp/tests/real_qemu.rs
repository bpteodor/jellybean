//! Talks to a real `qemu-system-aarch64 -machine none`. Skipped when QEMU is not installed.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use jellybean_qmp::{Qmp, CONNECT_TIMEOUT};

fn find_qemu() -> Option<PathBuf> {
    find("qemu-system-aarch64")
}

fn find(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .chain(["/opt/homebrew/bin".into(), "/usr/local/bin".into()])
        .map(|d| d.join(name))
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

/// What `query-block` says is in the drive of guest device `qdev` (None = no medium).
async fn medium(qmp: &Qmp, qdev: &str) -> Option<String> {
    let blocks = qmp.execute("query-block", None).await.unwrap();
    let dev = blocks
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["qdev"].as_str().is_some_and(|q| q.contains(qdev)))
        .unwrap_or_else(|| panic!("no {qdev} in {blocks}"));
    dev["inserted"]["file"].as_str().map(str::to_owned)
}

/// Swaps media in an empty and a filled AHCI CD-ROM, the way Jellybean attaches them.
#[tokio::test]
async fn real_qemu_changes_and_ejects_cd_media() {
    let Some(qemu) = find("qemu-system-x86_64") else {
        eprintln!("skipped: qemu-system-x86_64 not found");
        return;
    };
    let tmp = tempfile::tempdir().unwrap();
    for name in ["one.iso", "two.iso"] {
        std::fs::write(tmp.path().join(name), vec![0u8; 64 * 1024]).unwrap();
    }
    let one = tmp.path().join("one.iso");
    let two = tmp.path().join("two.iso");
    let mut child = Command::new(qemu)
        .args(["-machine", "q35", "-nodefaults", "-display", "none", "-S"])
        .args(["-qmp", "unix:qmp.sock,server=on,wait=off"])
        .arg("-blockdev")
        .arg(format!(
            "driver=raw,node-name=cd1,read-only=on,file.driver=file,file.filename={}",
            one.display()
        ))
        .args(["-device", "ide-cd,bus=ide.0,id=dev-cd0"])
        .args(["-device", "ide-cd,bus=ide.1,id=dev-cd1,drive=cd1"])
        .current_dir(tmp.path())
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let qmp = Qmp::connect(&tmp.path().join("qmp.sock"), CONNECT_TIMEOUT)
        .await
        .unwrap();
    let mut events = qmp.events();
    assert_eq!(medium(&qmp, "dev-cd0").await, None);
    let one_s = one.to_string_lossy().into_owned();
    let two_s = two.to_string_lossy().into_owned();
    assert_eq!(medium(&qmp, "dev-cd1").await.as_deref(), Some(&*one_s));

    // Insert into the empty drive; swap the filled one; eject.
    qmp.change_medium("dev-cd0", &two, "raw").await.unwrap();
    assert_eq!(medium(&qmp, "dev-cd0").await.as_deref(), Some(&*two_s));
    qmp.change_medium("dev-cd1", &two, "raw").await.unwrap();
    assert_eq!(medium(&qmp, "dev-cd1").await.as_deref(), Some(&*two_s));
    qmp.eject("dev-cd1", true).await.unwrap();
    assert_eq!(medium(&qmp, "dev-cd1").await, None);
    qmp.change_medium("dev-cd1", &one, "raw").await.unwrap();
    assert_eq!(medium(&qmp, "dev-cd1").await.as_deref(), Some(&*one_s));

    // Every tray move is announced with the device id.
    let mut trays = vec![];
    while let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_millis(500), events.recv()).await {
        if ev.name == "DEVICE_TRAY_MOVED" {
            trays.push((
                ev.data["id"].as_str().unwrap_or_default().to_owned(),
                ev.data["tray-open"].as_bool().unwrap(),
            ));
        }
    }
    assert!(trays.contains(&("dev-cd0".into(), false)), "{trays:?}");
    assert!(trays.contains(&("dev-cd1".into(), true)), "{trays:?}");

    // A missing file is a typed error and leaves the drive alone.
    let err = qmp
        .change_medium("dev-cd0", &tmp.path().join("none.iso"), "raw")
        .await
        .unwrap_err();
    assert!(
        matches!(err, jellybean_qmp::QmpError::Command { .. }),
        "{err}"
    );

    qmp.quit().await.unwrap();
    child.wait().unwrap();
}
