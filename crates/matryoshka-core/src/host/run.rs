//! Running short-lived helper commands (argument vectors only, never a shell).

use std::path::Path;
use std::process::Command;

use crate::{Error, Result};

/// Runs `program args…`, returning stdout. A non-zero exit becomes [`Error::Qemu`]
/// including stderr; a failure to spawn becomes [`Error::Io`].
pub fn run_capture(program: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new(program).args(args).output()?;
    if !out.status.success() {
        return Err(Error::Qemu(format!(
            "`{} {}` failed ({}): {}",
            program.display(),
            args.join(" "),
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::host::binaries::tests::fake_exe;

    #[test]
    fn reports_failures_with_stderr() {
        let dir = tempfile::tempdir().unwrap();
        let bin = fake_exe(dir.path(), "broken", "echo oops >&2; exit 3");
        let err = run_capture(&bin, &["--version"]).unwrap_err();
        assert!(
            matches!(err, Error::Qemu(ref m) if m.contains("oops")),
            "{err}"
        );
    }

    #[test]
    fn missing_program_is_io_error() {
        let err = run_capture(Path::new("/nonexistent/qemu"), &[]).unwrap_err();
        assert!(matches!(err, Error::Io(_)));
    }
}
