//! Exports an installed VM, imports it into a new library and boots the copy to its
//! login prompt. Needs a VM installed by the compat test, so ignored by default:
//!
//!   cargo test --release -p jellybean-core --test compat -- --ignored debian_arm64
//!   cargo test --release -p jellybean-core --test archive_real -- --ignored --nocapture

use std::path::PathBuf;
use std::time::{Duration, Instant};

use jellybean_core::host::{HostInfo, SearchPaths};
use jellybean_core::library::{discard_import, export_vm, unpack_archive, Bundle};
use jellybean_core::qemu::SERIAL_LOG;
use jellybean_core::runner::{lock, LaunchSpec, SerialTail, Supervisor};
use jellybean_core::{Library, QemuImg};

/// The VM to export: `$JELLYBEAN_ARCHIVE_VM`, else the compat test's Debian ARM VM.
fn source_vm() -> PathBuf {
    std::env::var_os("JELLYBEAN_ARCHIVE_VM")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME is set"))
                .join(".cache/jellybean-test/compat-vms/debian-arm64.jellybean")
        })
}

struct KillOnDrop(Option<u32>);
impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            lock::kill_qemu(pid);
        }
    }
}

#[tokio::test]
#[ignore = "needs an installed VM: see the module docs"]
async fn exported_vm_boots_after_import() {
    let src = source_vm();
    assert!(src.is_dir(), "{} is missing", src.display());
    let bundle = Bundle::load(&src).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let host = HostInfo::detect(&SearchPaths::from_env(None, None), tmp.path());
    let img = host.binaries.img.clone().map(QemuImg::new);

    let archive = tmp.path().join("vm.jellybean.tar.zst");
    let t = Instant::now();
    export_vm(&bundle, &archive, img.as_ref(), &mut |_| {}).unwrap();
    let size = std::fs::metadata(&archive).unwrap().len();
    eprintln!(
        "exported {} in {:.1?}: {:.2} GiB",
        bundle.config.name,
        t.elapsed(),
        size as f64 / (1u64 << 30) as f64
    );

    let lib = Library::open(tmp.path().join("VMs")).unwrap();
    let staging = lib.stage_import().unwrap();
    let t = Instant::now();
    let imported =
        unpack_archive(&archive, &staging, &mut |_| {}).and_then(|()| lib.publish_import(&staging));
    if imported.is_err() {
        discard_import(&staging);
    }
    let imported = imported.unwrap();
    eprintln!("imported in {:.1?}", t.elapsed());
    let config = imported.entry.config.unwrap();
    assert_eq!(config.id, bundle.config.id);
    let copy = lib.find(config.id).unwrap();
    if let Some(img) = &img {
        for d in copy.config.drives.iter().filter(|d| d.path.is_some()) {
            if let Some(p) = d.resolve(&copy.dir).filter(|p| p.starts_with(&copy.dir)) {
                img.info(&p).unwrap();
            }
        }
    }

    let spec = LaunchSpec::from_host(&host, copy.config.arch).unwrap();
    let sup = Supervisor::new();
    let started = sup.start(&copy, &spec).unwrap();
    let _guard = KillOnDrop(Some(started.pid));
    let mut tail = SerialTail::new(copy.dir.join(SERIAL_LOG));
    let mut serial = String::new();
    let begun = Instant::now();
    while !serial.contains("login:") {
        if let Some(c) = tail.read_new().unwrap() {
            serial.push_str(&c.text);
        }
        assert!(sup.state(config.id).is_active(), "QEMU ended:\n{serial}");
        assert!(
            begun.elapsed() < Duration::from_secs(180),
            "no login prompt; serial output:\n{serial}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    eprintln!(
        "the imported copy reached its login prompt in {:.0?}",
        begun.elapsed()
    );
    sup.kill(config.id).await.unwrap();
}
