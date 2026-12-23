//! Starts real disk-less VMs of both architectures with a TPM (and Secure Boot where the
//! firmware has it) through the supervisor:
//! swtpm comes up, QEMU sees the TPM, its state lands in `tpm/`, and swtpm exits with
//! QEMU. Skipped when QEMU, its firmware or swtpm is not installed.

use std::time::Duration;

use jellybean_core::config::{preset, NetworkMode};
use jellybean_core::host::{HostInfo, SearchPaths};
use jellybean_core::library::{HostLimits, Tools};
use jellybean_core::runner::{tpm, LaunchSpec, Supervisor, VmState};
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
async fn vms_with_a_tpm_start_and_stop_swtpm() {
    let tmp = tempfile::tempdir().unwrap();
    let host = HostInfo::detect(&SearchPaths::from_env(None, None), tmp.path());
    let (Some(img), true, Some(_)) = (
        host.binaries.img.clone(),
        host.firmware.missing().is_empty(),
        host.swtpm.as_ref(),
    ) else {
        eprintln!("skipped: qemu-img, edk2 firmware or swtpm not found");
        return;
    };
    let lib = Library::open(tmp.path().join("VMs")).unwrap();
    let tools = Tools {
        qemu_img: Some(QemuImg::new(img)),
        firmware: host.firmware.clone(),
    };
    let limits = HostLimits {
        cpus: 64,
        memory_mib: 1 << 20,
    };
    for arch in Arch::ALL {
        let Ok(spec) = LaunchSpec::from_host(&host, arch) else {
            eprintln!("skipped {arch:?}: no qemu-system binary");
            continue;
        };
        let mut config = preset(arch, OsKind::Other);
        config.name = format!("TPM {arch:?}");
        config.drives.clear();
        config.network.mode = NetworkMode::None;
        config.display.vnc = false;
        config.system.memory_mib = 256;
        config.system.cores = 1;
        config.system.tpm = true;
        // Windows 11's other requirement, where this QEMU has the firmware for it.
        config.system.secure_boot = host.firmware.secure_boot(arch);
        let entry = lib.create_vm(&config, None, &tools, limits).unwrap();
        let id = entry.config.as_ref().unwrap().id;
        let bundle = lib.find(id).unwrap();

        let sup = Supervisor::new();
        sup.start(&bundle, &spec).unwrap();
        wait_for(&sup, id, VmState::Running).await;
        // The firmware gets going (the SMM variable store with Secure Boot) and the
        // VM keeps running.
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(sup.state(id), VmState::Running, "{arch:?}");
        let swtpm_pid = tpm::live_swtpm_pid(&bundle.dir).expect("swtpm runs");
        let tpms = sup
            .qmp(id)
            .unwrap()
            .execute("query-tpm", None)
            .await
            .unwrap();
        let model = tpms[0]["model"].as_str().unwrap_or_default().to_owned();
        assert!(model.starts_with("tpm-tis"), "{arch:?}: {tpms}");
        assert_eq!(tpms[0]["options"]["type"], "emulator");
        assert!(
            bundle.dir.join("tpm/tpm2-00.permall").exists(),
            "TPM state is kept in the bundle"
        );

        sup.kill(id).await.unwrap();
        assert_eq!(sup.state(id), VmState::Stopped);
        // swtpm runs with --terminate: it leaves once QEMU closes the connection.
        let mut gone = false;
        for _ in 0..100 {
            if tpm::live_swtpm_pid(&bundle.dir) != Some(swtpm_pid) {
                gone = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(gone, "{arch:?}: swtpm exits with QEMU");

        // A second start reuses the same state folder.
        sup.start(&bundle, &spec).unwrap();
        wait_for(&sup, id, VmState::Running).await;
        sup.kill(id).await.unwrap();
    }
}
