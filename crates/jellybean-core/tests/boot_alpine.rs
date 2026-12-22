//! Boots the Alpine "virt" live ISOs headless and waits for the login prompt on the
//! serial console. Slow and needs the ISOs, so ignored by default:
//!
//!   scripts/fetch-test-images.sh
//!   cargo test -p jellybean-core --test boot_alpine -- --ignored --nocapture

use std::path::PathBuf;
use std::time::{Duration, Instant};

use jellybean_core::config::{preset, AccelPref, DriveKind, NetworkMode};
use jellybean_core::host::{HostInfo, SearchPaths};
use jellybean_core::library::{HostLimits, NewDiskSpec, Tools};
use jellybean_core::qemu::SERIAL_LOG;
use jellybean_core::runner::{lock, LaunchSpec, SerialTail, Supervisor, VmState};
use jellybean_core::{Arch, Library, OsKind, QemuImg};

/// `~/.cache/jellybean-test`, or `$JELLYBEAN_TEST_CACHE`.
fn cache_dir() -> PathBuf {
    std::env::var_os("JELLYBEAN_TEST_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME is set"))
                .join(".cache/jellybean-test")
        })
}

/// Kills QEMU if the test fails half-way.
struct KillOnDrop(Option<u32>);
impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            lock::kill_qemu(pid);
        }
    }
}

/// Boots the Alpine ISO for `arch` and returns the serial output up to "login:".
async fn boot_to_login(arch: Arch, accel: AccelPref, timeout: Duration) -> String {
    let name = match arch {
        Arch::X86_64 => "x86_64",
        Arch::Aarch64 => "aarch64",
    };
    let iso = cache_dir().join(format!("alpine-virt-{name}.iso"));
    assert!(
        iso.exists(),
        "{} is missing: run scripts/fetch-test-images.sh",
        iso.display()
    );
    let tmp = tempfile::tempdir().unwrap();
    let host = HostInfo::detect(&SearchPaths::from_env(None, None), tmp.path());
    let img = host.binaries.img.clone().expect("qemu-img is installed");
    let spec = LaunchSpec::from_host(&host, arch).expect("QEMU for the guest is installed");
    let lib = Library::open(tmp.path().join("VMs")).unwrap();
    let mut config = preset(arch, OsKind::Linux);
    config.name = format!("Alpine {arch:?}");
    config.system.memory_mib = 1024;
    config.system.accel_pref = accel;
    config.network.mode = NetworkMode::None;
    let tools = Tools {
        qemu_img: Some(QemuImg::new(img)),
        firmware: host.firmware.clone(),
    };
    let limits = HostLimits {
        cpus: 64,
        memory_mib: 1 << 20,
    };
    let entry = lib
        .create_vm(&config, Some(NewDiskSpec { size_gib: 1 }), &tools, limits)
        .unwrap();
    let mut vm = entry.config.unwrap();
    let cd = vm
        .drives
        .iter_mut()
        .find(|d| d.kind == DriveKind::Cdrom)
        .expect("the Linux preset has a CD drive");
    cd.path = Some(iso);
    lib.update_vm(&vm, limits).unwrap();
    let bundle = lib.find(vm.id).unwrap();

    let sup = Supervisor::new();
    let started = sup.start(&bundle, &spec).unwrap();
    let _guard = KillOnDrop(Some(started.pid));
    eprintln!(
        "booting {arch:?} with {:?}; log {}",
        started.accel.accel,
        started.log.display()
    );
    let mut tail = SerialTail::new(bundle.dir.join(SERIAL_LOG));
    let mut serial = String::new();
    let begun = Instant::now();
    while !serial.contains("login:") {
        if let Some(c) = tail.read_new().unwrap() {
            serial.push_str(&c.text);
        }
        let state = sup.state(vm.id);
        assert!(state.is_active(), "QEMU ended: {state:?}\n{serial}");
        assert!(
            begun.elapsed() < timeout,
            "no login prompt after {timeout:?}; serial output:\n{serial}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    eprintln!("login prompt after {:.0?}", begun.elapsed());
    sup.kill(vm.id).await.unwrap();
    assert_eq!(sup.state(vm.id), VmState::Stopped);
    serial
}

#[tokio::test]
#[ignore = "boots a real ISO: run scripts/fetch-test-images.sh, then use --ignored"]
async fn alpine_aarch64_boots_to_login() {
    let serial = boot_to_login(Arch::Aarch64, AccelPref::Auto, Duration::from_secs(120)).await;
    assert!(serial.contains("Welcome to Alpine"), "{serial}");
}

#[tokio::test]
#[ignore = "boots a real ISO: run scripts/fetch-test-images.sh, then use --ignored"]
async fn alpine_x86_64_boots_to_login_under_tcg() {
    let serial = boot_to_login(Arch::X86_64, AccelPref::Tcg, Duration::from_secs(300)).await;
    assert!(serial.contains("Welcome to Alpine"), "{serial}");
}
