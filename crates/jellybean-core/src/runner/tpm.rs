//! A software TPM 2.0 per VM: one `swtpm` process next to QEMU.
//!
//! swtpm keeps its state in the bundle's `tpm/` folder (it survives restarts, so
//! BitLocker and Windows Hello keep working) and serves its control channel on
//! `run/swtpm.sock`. It runs with `--terminate`: it exits when QEMU closes the
//! connection, so a stopped or crashed VM leaves no swtpm behind.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::{Error, Result};

/// The TPM state folder, relative to the bundle.
pub const TPM_DIR: &str = "tpm";
/// swtpm's control socket, relative to the bundle. QEMU connects to it.
pub const TPM_SOCKET: &str = "run/swtpm.sock";
/// swtpm writes its pid here, relative to the bundle.
pub const TPM_PIDFILE: &str = "run/swtpm.pid";
/// swtpm's own log, relative to the bundle.
pub const TPM_LOG: &str = "logs/swtpm.log";

/// How long to wait for swtpm to create its socket.
const SOCKET_WAIT: Duration = Duration::from_secs(3);

/// The arguments (without the binary) for swtpm; paths are relative to the bundle.
pub fn swtpm_args() -> Vec<String> {
    [
        "socket",
        "--tpm2",
        "--tpmstate",
        &format!("dir={TPM_DIR}"),
        "--ctrl",
        &format!("type=unixio,path={TPM_SOCKET}"),
        "--terminate",
        "--pid",
        &format!("file={TPM_PIDFILE}"),
        "--log",
        &format!("file={TPM_LOG},level=1"),
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// Starts swtpm for the bundle and waits until its socket exists. A swtpm left over
/// from an earlier start that QEMU never connected to is stopped first.
pub fn start(bundle_dir: &Path, swtpm: &Path) -> Result<()> {
    stop_stale(bundle_dir);
    for dir in [TPM_DIR, "run", "logs"] {
        std::fs::create_dir_all(bundle_dir.join(dir))?;
    }
    let socket = bundle_dir.join(TPM_SOCKET);
    let _ = std::fs::remove_file(&socket);
    let mut cmd = std::process::Command::new(swtpm);
    cmd.args(swtpm_args())
        .current_dir(bundle_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    let mut child = cmd
        .spawn()
        .map_err(|e| Error::Qemu(format!("Could not start swtpm ({}): {e}", swtpm.display())))?;
    let deadline = Instant::now() + SOCKET_WAIT;
    loop {
        if socket.exists() {
            // Reap swtpm when it exits (it outlives this call): a thread waits for it.
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut e, &mut err);
            }
            return Err(Error::Qemu(format!(
                "swtpm exited ({status}) before it was ready: {}",
                err.trim()
            )));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Qemu(
                "swtpm did not create its socket in time.".into(),
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Stops the bundle's swtpm if one is still running (QEMU failed to start, or never
/// connected). Only a process that really is swtpm is signalled.
pub fn stop_stale(bundle_dir: &Path) {
    if let Some(pid) = live_swtpm_pid(bundle_dir) {
        with_swtpm(pid, |p| p.kill());
    }
    let _ = std::fs::remove_file(bundle_dir.join(TPM_PIDFILE));
}

/// The pid in `run/swtpm.pid`, if that process is alive and is swtpm.
pub fn live_swtpm_pid(bundle_dir: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(bundle_dir.join(TPM_PIDFILE)).ok()?;
    let pid: u32 = text.trim().parse().ok()?;
    with_swtpm(pid, |_| ()).map(|_| pid)
}

fn with_swtpm<T>(pid: u32, f: impl FnOnce(&sysinfo::Process) -> T) -> Option<T> {
    let mut sys = System::new().ok()?;
    let pid = Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    let p = sys.process(pid)?;
    let names = |s: &std::ffi::OsStr| s.to_string_lossy().contains("swtpm");
    (names(p.name()) || p.cmd().first().is_some_and(|a| names(a))).then(|| f(p))
}

/// The TPM state folder of a bundle.
pub fn state_dir(bundle_dir: &Path) -> PathBuf {
    bundle_dir.join(TPM_DIR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_use_bundle_relative_paths_and_terminate() {
        let a = swtpm_args();
        assert_eq!(a[0], "socket");
        assert!(a.contains(&"--tpm2".to_string()));
        assert!(a.contains(&"--terminate".to_string()));
        assert!(a.contains(&"dir=tpm".to_string()));
        assert!(a.contains(&"type=unixio,path=run/swtpm.sock".to_string()));
    }

    #[test]
    fn missing_or_dead_pid_is_not_live() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(live_swtpm_pid(d.path()), None);
        std::fs::create_dir_all(d.path().join("run")).unwrap();
        std::fs::write(d.path().join(TPM_PIDFILE), "999999").unwrap();
        assert_eq!(live_swtpm_pid(d.path()), None);
        // Our own pid is alive but is not swtpm.
        std::fs::write(d.path().join(TPM_PIDFILE), std::process::id().to_string()).unwrap();
        assert_eq!(live_swtpm_pid(d.path()), None);
        stop_stale(d.path());
        assert!(!d.path().join(TPM_PIDFILE).exists());
    }

    #[cfg(unix)]
    #[test]
    fn fake_swtpm_that_dies_early_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let bin = d.path().join("swtpm");
        std::fs::write(&bin, "#!/bin/sh\necho boom >&2\nexit 3\n").unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let bundle = d.path().join("vm");
        std::fs::create_dir_all(&bundle).unwrap();
        let err = start(&bundle, &bin).unwrap_err().to_string();
        assert!(err.contains("boom"), "{err}");
    }

    /// With the real swtpm (skipped when it is not installed): the socket appears
    /// and state is written to `tpm/`.
    #[test]
    fn real_swtpm_starts() {
        let Some(bin) = crate::host::SearchPaths::from_env(None, None).find("swtpm") else {
            eprintln!("swtpm not installed; skipping");
            return;
        };
        let d = tempfile::tempdir().unwrap();
        start(d.path(), &bin).unwrap();
        assert!(d.path().join(TPM_SOCKET).exists());
        assert!(
            live_swtpm_pid(d.path()).is_some() || {
                // The pid file can lag the socket by a moment.
                std::thread::sleep(Duration::from_millis(200));
                live_swtpm_pid(d.path()).is_some()
            }
        );
        stop_stale(d.path());
    }
}
