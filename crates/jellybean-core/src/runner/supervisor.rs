//! Starts QEMU processes and keeps track of them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use uuid::Uuid;

use super::logs;
use crate::host::{Accel, FirmwareInfo, HostInfo};
use crate::library::Bundle;
use crate::qemu::{build_args, pick_accel, AccelChoice, LaunchContext};
use crate::{Arch, Error, Result};

/// What starting a VM needs to know about the host.
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    /// The `qemu-system-*` binary for the guest's architecture.
    pub binary: PathBuf,
    pub host_arch: Option<Arch>,
    /// Accelerators that binary offers on this host.
    pub accelerators: Vec<Accel>,
    pub firmware: FirmwareInfo,
    /// User "advanced" arguments, shell syntax.
    pub extra_args: String,
}

impl LaunchSpec {
    /// The spec for a guest of `arch` from detected host facts.
    pub fn from_host(host: &HostInfo, arch: Arch) -> Result<LaunchSpec> {
        let guest = host.guests.iter().find(|g| g.arch == arch);
        let binary = guest.and_then(|g| g.binary.clone()).ok_or_else(|| {
            Error::NotFound(format!(
                "{} was not found. Install QEMU to run this VM.",
                arch.qemu_system_binary()
            ))
        })?;
        Ok(LaunchSpec {
            binary,
            host_arch: host.host_arch,
            accelerators: guest.map(|g| g.accelerators.clone()).unwrap_or_default(),
            firmware: host.firmware.clone(),
            extra_args: String::new(),
        })
    }
}

/// The result of [`Supervisor::start`].
#[derive(Debug, Clone)]
pub struct Started {
    pub pid: u32,
    pub accel: AccelChoice,
    /// The log file QEMU's stdout and stderr go to.
    pub log: PathBuf,
}

/// One QEMU process started by this app.
#[derive(Debug)]
struct Instance {
    pid: u32,
    #[allow(dead_code)] // read by the exit watcher (M2.2.3)
    log: PathBuf,
    #[allow(dead_code)]
    child: tokio::process::Child,
}

/// Owns the QEMU processes. Cheap to clone; must be used inside a tokio runtime.
#[derive(Debug, Clone, Default)]
pub struct Supervisor {
    vms: Arc<Mutex<HashMap<Uuid, Instance>>>,
}

impl Supervisor {
    pub fn new() -> Supervisor {
        Supervisor::default()
    }

    /// Starts QEMU for `bundle`. QEMU runs in the bundle folder with stdout and stderr
    /// going to a new `logs/qemu-<timestamp>.log` (the newest five are kept). It gets
    /// its own process group, so it survives the app being interrupted.
    pub fn start(&self, bundle: &Bundle, spec: &LaunchSpec) -> Result<Started> {
        let vm = &bundle.config;
        let mut vms = self.lock();
        if vms.contains_key(&vm.id) {
            return Err(Error::Busy(format!("\"{}\" is already running.", vm.name)));
        }
        let accel = pick_accel(
            vm.arch,
            spec.host_arch,
            &spec.accelerators,
            vm.system.accel_pref,
        )?;
        let args = build_args(
            vm,
            &LaunchContext {
                bundle_dir: &bundle.dir,
                accel: accel.clone(),
                firmware: &spec.firmware,
                extra_args: &spec.extra_args,
            },
        )?;
        std::fs::create_dir_all(bundle.dir.join("run"))?;
        let (log, file) = logs::new_log(
            &bundle.dir.join("logs"),
            SystemTime::now(),
            &log_header(&spec.binary, &args, &bundle.dir, &accel),
        )?;
        let mut cmd = tokio::process::Command::new(&spec.binary);
        cmd.args(&args)
            .current_dir(&bundle.dir)
            .stdin(Stdio::null())
            .stdout(Stdio::from(file.try_clone()?))
            .stderr(Stdio::from(file));
        #[cfg(unix)]
        cmd.process_group(0);
        let child = cmd
            .spawn()
            .map_err(|e| Error::Qemu(format!("Could not start {}: {e}", spec.binary.display())))?;
        let pid = child.id().unwrap_or_default();
        vms.insert(
            vm.id,
            Instance {
                pid,
                log: log.clone(),
                child,
            },
        );
        Ok(Started { pid, accel, log })
    }

    /// The pid of the VM's QEMU, if this app started it and it is tracked.
    pub fn pid(&self, id: Uuid) -> Option<u32> {
        self.lock().get(&id).map(|i| i.pid)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Uuid, Instance>> {
        self.vms.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn log_header(binary: &Path, args: &[String], dir: &Path, accel: &AccelChoice) -> String {
    let mut words = vec![binary.to_string_lossy().into_owned()];
    words.extend(args.iter().cloned());
    let line =
        shlex::try_join(words.iter().map(String::as_str)).unwrap_or_else(|_| words.join(" "));
    format!(
        "# Started by Jellybean {}\n# Accelerator: {} ({})\n# Working directory: {}\n# {line}\n\n",
        env!("CARGO_PKG_VERSION"),
        accel.accel.qemu_name(),
        accel.reason,
        dir.display(),
    )
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use crate::config::preset;
    use crate::host::binaries::tests::fake_exe;
    use crate::OsKind;

    /// A bundle for a BIOS x86 VM (no firmware needed) in `root`.
    pub(crate) fn bundle(root: &Path) -> Bundle {
        let mut vm = preset(Arch::X86_64, OsKind::Linux);
        vm.name = "Fake".into();
        vm.system.firmware = crate::config::Firmware::Bios;
        vm.drives.clear();
        Bundle::create(root, &vm).unwrap()
    }

    pub(crate) fn spec(bin: PathBuf) -> LaunchSpec {
        LaunchSpec {
            binary: bin,
            host_arch: Some(Arch::Aarch64),
            accelerators: vec![Accel::Tcg, Accel::Hvf],
            firmware: FirmwareInfo::default(),
            extra_args: String::new(),
        }
    }

    #[tokio::test]
    async fn spawns_in_the_bundle_with_output_in_a_log() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = fake_exe(
            tmp.path(),
            "qemu-system-x86_64",
            "echo \"cwd=$(pwd)\"; echo \"args=$*\"; echo oops >&2",
        );
        let b = bundle(tmp.path());
        let sup = Supervisor::new();
        let started = sup.start(&b, &spec(bin)).unwrap();
        assert!(started.pid > 0);
        assert_eq!(started.accel.accel, Accel::Tcg);
        assert_eq!(sup.pid(b.config.id), Some(started.pid));
        // Wait for the fake to finish writing.
        for _ in 0..100 {
            if std::fs::read_to_string(&started.log)
                .unwrap()
                .contains("oops")
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        let log = std::fs::read_to_string(&started.log).unwrap();
        assert!(log.starts_with("# Started by Jellybean"), "{log}");
        assert!(log.contains("-accel 'tcg,thread=multi'"), "{log}");
        let cwd = std::fs::canonicalize(&b.dir).unwrap();
        assert!(log.contains(&format!("cwd={}", cwd.display())), "{log}");
        assert!(log.contains("args=-name Fake -uuid"), "{log}");
        assert!(log.contains("oops"), "{log}");
        assert!(started.log.starts_with(b.dir.join("logs")));
        assert!(b.dir.join("run").is_dir());
        assert!(matches!(
            sup.start(&b, &spec("/x".into())),
            Err(Error::Busy(_))
        ));
    }

    #[tokio::test]
    async fn missing_binary_is_a_qemu_error() {
        let tmp = tempfile::tempdir().unwrap();
        let b = bundle(tmp.path());
        let err = Supervisor::new()
            .start(&b, &spec(tmp.path().join("nope")))
            .unwrap_err();
        assert!(matches!(err, Error::Qemu(_)), "{err:?}");
    }
}
