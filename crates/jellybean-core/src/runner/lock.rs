//! One QEMU per bundle: the pid file in `run/` acts as the lock.

use std::path::Path;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::qemu::{PIDFILE, QMP_SOCKET};
use crate::{Error, Result};

/// The pid in the bundle's `run/qemu.pid`, if that process is alive and is QEMU.
pub fn live_qemu_pid(bundle_dir: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(bundle_dir.join(PIDFILE)).ok()?;
    let pid: u32 = text.trim().parse().ok()?;
    is_qemu(pid).then_some(pid)
}

/// True when `pid` is a running process whose name or command line names QEMU.
pub fn is_qemu(pid: u32) -> bool {
    with_qemu(pid, |_| ()).is_some()
}

/// Sends SIGKILL to `pid` if it is a running QEMU (never to a process that merely
/// reused the pid). Returns true when the signal was sent.
pub fn kill_qemu(pid: u32) -> bool {
    with_qemu(pid, |p| p.kill()).unwrap_or(false)
}

/// Runs `f` on process `pid` if it is alive and is QEMU.
fn with_qemu<T>(pid: u32, f: impl FnOnce(&sysinfo::Process) -> T) -> Option<T> {
    let mut sys = System::new().ok()?;
    let pid = Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );
    let p = sys.process(pid)?;
    let names_qemu = |s: &std::ffi::OsStr| s.to_string_lossy().contains("qemu-system");
    (names_qemu(p.name()) || p.cmd().iter().take(2).any(|a| names_qemu(a))).then(|| f(p))
}

/// Refuses when a live QEMU owns the bundle; otherwise deletes a stale pid file and
/// QMP socket left by a QEMU that is gone.
pub fn acquire(bundle_dir: &Path, vm_name: &str) -> Result<()> {
    if let Some(pid) = live_qemu_pid(bundle_dir) {
        return Err(Error::Busy(format!(
            "\"{vm_name}\" is already running (QEMU process {pid})."
        )));
    }
    for stale in [PIDFILE, QMP_SOCKET] {
        match std::fs::remove_file(bundle_dir.join(stale)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::host::binaries::tests::fake_exe;
    use std::process::{Child, Command};

    fn run_dir(dir: &Path) {
        std::fs::create_dir_all(dir.join("run")).unwrap();
    }

    fn write_pid(dir: &Path, pid: u32) {
        std::fs::write(dir.join(PIDFILE), format!("{pid}\n")).unwrap();
    }

    struct Kill(Child);
    impl Drop for Kill {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    #[test]
    fn live_qemu_is_busy() {
        let tmp = tempfile::tempdir().unwrap();
        run_dir(tmp.path());
        let bin = fake_exe(tmp.path(), "qemu-system-aarch64", "sleep 5");
        let child = Kill(Command::new(&bin).spawn().unwrap());
        write_pid(tmp.path(), child.0.id());
        // Give the shell a moment to exec.
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(live_qemu_pid(tmp.path()), Some(child.0.id()));
        let err = acquire(tmp.path(), "Alpine").unwrap_err();
        assert!(matches!(err, Error::Busy(_)), "{err:?}");
        assert!(tmp.path().join(PIDFILE).exists());
    }

    #[test]
    fn other_processes_and_dead_pids_are_stale() {
        let tmp = tempfile::tempdir().unwrap();
        run_dir(tmp.path());
        let sleeper = Kill(Command::new("sleep").arg("5").spawn().unwrap());
        write_pid(tmp.path(), sleeper.0.id());
        std::fs::write(tmp.path().join(QMP_SOCKET), "").unwrap();
        assert_eq!(live_qemu_pid(tmp.path()), None);
        acquire(tmp.path(), "Alpine").unwrap();
        assert!(!tmp.path().join(PIDFILE).exists());
        assert!(!tmp.path().join(QMP_SOCKET).exists());

        let mut dead = Command::new("true").spawn().unwrap();
        dead.wait().unwrap();
        write_pid(tmp.path(), dead.id());
        acquire(tmp.path(), "Alpine").unwrap();
        assert!(!tmp.path().join(PIDFILE).exists());
    }

    #[test]
    fn no_or_garbage_pid_file_is_fine() {
        let tmp = tempfile::tempdir().unwrap();
        acquire(tmp.path(), "x").unwrap();
        run_dir(tmp.path());
        std::fs::write(tmp.path().join(PIDFILE), "not a pid").unwrap();
        acquire(tmp.path(), "x").unwrap();
    }
}
