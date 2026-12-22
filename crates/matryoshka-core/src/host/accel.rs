//! Accelerator detection (`qemu-system-* -accel help`) and the "native" decision.

use std::path::Path;

use serde::{Deserialize, Serialize};
use specta::Type;

use super::run::run_capture;
use crate::{Arch, Result};

/// A QEMU accelerator Matryoshka knows about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum Accel {
    /// Apple Hypervisor.framework (macOS).
    Hvf,
    /// Linux KVM.
    Kvm,
    /// Windows Hypervisor Platform.
    Whpx,
    /// QEMU's portable emulator (always slow, always works).
    Tcg,
}

impl Accel {
    /// The name QEMU uses on the command line.
    pub fn qemu_name(self) -> &'static str {
        match self {
            Accel::Hvf => "hvf",
            Accel::Kvm => "kvm",
            Accel::Whpx => "whpx",
            Accel::Tcg => "tcg",
        }
    }

    fn from_qemu_name(name: &str) -> Option<Accel> {
        match name {
            "hvf" => Some(Accel::Hvf),
            "kvm" => Some(Accel::Kvm),
            "whpx" => Some(Accel::Whpx),
            "tcg" => Some(Accel::Tcg),
            _ => None,
        }
    }

    /// True for hardware virtualisation (everything but TCG).
    pub fn is_hypervisor(self) -> bool {
        !matches!(self, Accel::Tcg)
    }
}

/// Parses `-accel help` output. Handles the one-per-line form
/// (`Accelerators supported in QEMU binary:\ntcg\nhvf`) and the older
/// comma list (`Possible accelerators: kvm, xen, tcg`). Unknown names are ignored.
pub fn parse_accel_help(output: &str) -> Vec<Accel> {
    let mut found = Vec::new();
    for line in output.lines() {
        let list = match line.split_once(':') {
            Some((_, rest)) => rest,
            None => line,
        };
        for word in list.split([',', ' ', '\t']) {
            if let Some(a) = Accel::from_qemu_name(word.trim()) {
                if !found.contains(&a) {
                    found.push(a);
                }
            }
        }
    }
    found
}

/// Runs `<binary> -accel help` and returns the accelerators QEMU was built with,
/// dropping hypervisors the host cannot actually use (e.g. `kvm` without `/dev/kvm`).
pub fn detect_accelerators(binary: &Path) -> Result<Vec<Accel>> {
    let out = run_capture(binary, &["-accel", "help"])?;
    Ok(parse_accel_help(&out)
        .into_iter()
        .filter(|a| host_can_use(*a))
        .collect())
}

fn host_can_use(accel: Accel) -> bool {
    match accel {
        Accel::Kvm => Path::new("/dev/kvm").exists(),
        _ => true,
    }
}

/// A guest runs "natively" when it has the host's architecture and a hypervisor is available.
pub fn is_native(guest: Arch, host: Option<Arch>, accels: &[Accel]) -> bool {
    host == Some(guest) && accels.iter().any(|a| a.is_hypervisor())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_one_per_line_output() {
        let out = "Accelerators supported in QEMU binary:\ntcg\nhvf\n";
        assert_eq!(parse_accel_help(out), vec![Accel::Tcg, Accel::Hvf]);
    }

    #[test]
    fn parses_linux_and_windows_outputs() {
        let linux = "Accelerators supported in QEMU binary:\ntcg\nkvm\nxen\n";
        assert_eq!(parse_accel_help(linux), vec![Accel::Tcg, Accel::Kvm]);
        let win = "Accelerators supported in QEMU binary:\ntcg\nwhpx\n";
        assert_eq!(parse_accel_help(win), vec![Accel::Tcg, Accel::Whpx]);
    }

    #[test]
    fn parses_old_comma_list() {
        let out = "Possible accelerators: kvm, xen, hax, tcg\n";
        assert_eq!(parse_accel_help(out), vec![Accel::Kvm, Accel::Tcg]);
    }

    #[test]
    fn empty_output_has_no_accelerators() {
        assert!(parse_accel_help("").is_empty());
    }

    #[test]
    fn native_needs_same_arch_and_a_hypervisor() {
        use Arch::*;
        let cases = [
            (Aarch64, Some(Aarch64), vec![Accel::Tcg, Accel::Hvf], true),
            (X86_64, Some(Aarch64), vec![Accel::Tcg, Accel::Hvf], false),
            (Aarch64, Some(Aarch64), vec![Accel::Tcg], false),
            (X86_64, Some(X86_64), vec![Accel::Kvm, Accel::Tcg], true),
            (X86_64, Some(X86_64), vec![Accel::Whpx], true),
            (X86_64, None, vec![Accel::Kvm], false),
        ];
        for (guest, host, accels, want) in cases {
            assert_eq!(
                is_native(guest, host, &accels),
                want,
                "{guest:?} on {host:?} {accels:?}"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn detects_by_running_the_binary() {
        let dir = tempfile::tempdir().unwrap();
        let bin = crate::host::binaries::tests::fake_exe(
            dir.path(),
            "qemu-system-aarch64",
            "printf 'Accelerators supported in QEMU binary:\\ntcg\\nhvf\\n'",
        );
        assert_eq!(
            detect_accelerators(&bin).unwrap(),
            vec![Accel::Tcg, Accel::Hvf]
        );
    }
}
