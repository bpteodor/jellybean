//! Runs a real (disk-less, UEFI-only) AArch64 VM through the supervisor: QMP-driven
//! states, pause/resume, and adoption of a QEMU left running by an earlier app session.
//! Skipped when QEMU or its firmware is not installed.

use std::process::Stdio;
use std::time::Duration;

use jellybean_core::config::{preset, NetworkMode};
use jellybean_core::host::{HostInfo, SearchPaths};
use jellybean_core::library::{HostLimits, Tools};
use jellybean_core::qemu::{build_args, pick_accel, LaunchContext, SERIAL_LOG};
use jellybean_core::runner::{LaunchSpec, SerialTail, ShutdownOutcome, Supervisor, VmState};
use jellybean_core::{Arch, Library, OsKind, QemuImg};
use uuid::Uuid;

async fn wait_for(sup: &Supervisor, id: Uuid, want: VmState) {
    for _ in 0..200 {
        if sup.state(id) == want {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("wanted {want:?}, still {:?}", sup.state(id));
}

#[tokio::test]
async fn start_pause_resume_adopt_quit() {
    let tmp = tempfile::tempdir().unwrap();
    let host = HostInfo::detect(&SearchPaths::from_env(None, None), tmp.path());
    let (Some(img), true) = (
        host.binaries.img.clone(),
        host.firmware.missing().is_empty(),
    ) else {
        eprintln!("skipped: qemu-img or edk2 firmware not found");
        return;
    };
    let Ok(spec) = LaunchSpec::from_host(&host, Arch::Aarch64) else {
        eprintln!("skipped: no qemu-system-aarch64");
        return;
    };
    let lib = Library::open(tmp.path().join("VMs")).unwrap();
    let mut config = preset(Arch::Aarch64, OsKind::Other);
    config.name = "Supervised".into();
    config.drives.clear();
    config.network.mode = NetworkMode::None;
    config.system.memory_mib = 256;
    config.system.cores = 1;
    let tools = Tools {
        qemu_img: Some(QemuImg::new(img)),
        firmware: host.firmware.clone(),
    };
    let limits = HostLimits {
        cpus: 64,
        memory_mib: 1 << 20,
    };
    let entry = lib.create_vm(&config, None, &tools, limits).unwrap();
    let id = entry.config.as_ref().unwrap().id;
    let bundle = lib.find(id).unwrap();

    // Started by the supervisor: QMP drives the state.
    let sup = Supervisor::new();
    sup.start(&bundle, &spec).unwrap();
    wait_for(&sup, id, VmState::Running).await;
    // The UEFI firmware writes to the serial port, which goes to run/serial.log.
    let mut tail = SerialTail::new(bundle.dir.join(SERIAL_LOG));
    let mut serial = String::new();
    for _ in 0..100 {
        if let Some(c) = tail.read_new().unwrap() {
            serial.push_str(&c.text);
        }
        if !serial.trim().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(!serial.trim().is_empty(), "no serial output");
    sup.pause(id).await.unwrap();
    wait_for(&sup, id, VmState::Paused).await;
    sup.reset(id).await.unwrap();
    sup.resume(id).await.unwrap();
    wait_for(&sup, id, VmState::Running).await;
    // Starting it again is refused by the pid-file lock.
    assert!(Supervisor::new().start(&bundle, &spec).is_err());
    // A disk-less guest may or may not act on the power button; either way the
    // VM ends up stopped or back to Running.
    match sup.shutdown(id, Duration::from_secs(3)).await.unwrap() {
        ShutdownOutcome::Stopped => {
            assert_eq!(sup.state(id), VmState::Stopped);
            sup.start(&bundle, &spec).unwrap();
            wait_for(&sup, id, VmState::Running).await;
        }
        ShutdownOutcome::TimedOut => assert_eq!(sup.state(id), VmState::Running),
    }
    // Force stop: QMP quit is enough, no SIGKILL needed.
    sup.kill(id).await.unwrap();
    assert_eq!(sup.state(id), VmState::Stopped);

    // Left running by an earlier session of the app: QEMU runs, nobody holds its QMP
    // socket (QEMU serves one client at a time). A new supervisor adopts it.
    let accel = pick_accel(
        Arch::Aarch64,
        spec.host_arch,
        &spec.accelerators,
        config.system.accel_pref,
    )
    .unwrap();
    let args = build_args(
        &bundle.config,
        &LaunchContext {
            bundle_dir: &bundle.dir,
            accel: accel.clone(),
            firmware: &spec.firmware,
            extra_args: "",
            console: None,
        },
    )
    .unwrap();
    let mut orphan = std::process::Command::new(&spec.binary)
        .args(&args)
        .current_dir(&bundle.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let again = Supervisor::new();
    let mut adopted = false;
    for _ in 0..100 {
        // QEMU writes its pid file shortly after it starts.
        if again.adopt(&bundle, Some(accel.clone())) {
            adopted = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(adopted, "a live QEMU is adopted");
    wait_for(&again, id, VmState::Running).await;
    assert_eq!(again.pid(id), Some(orphan.id()));
    assert!(!again.adopt(&bundle, None), "adopted only once");
    assert!(Supervisor::new().start(&bundle, &spec).is_err());

    again.qmp(id).unwrap().quit().await.unwrap();
    // The app is not its parent: the closed QMP connection is taken as the exit.
    let _ = orphan.wait();
    wait_for(&again, id, VmState::Stopped).await;
    assert!(!again.adopt(&bundle, None), "nothing left to adopt");
}
