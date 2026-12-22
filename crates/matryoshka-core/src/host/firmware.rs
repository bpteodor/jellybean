//! Locating the UEFI (edk2) firmware that ships with QEMU, under `<qemu prefix>/share/qemu`.
//! Missing firmware is reported as a warning, never as an error.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;

use crate::Arch;

/// Whether a firmware file is the read-only code image or the per-VM variable store template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum FirmwareRole {
    Code,
    Vars,
}

/// One firmware file Matryoshka looks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct FirmwareFile {
    pub arch: Arch,
    pub role: FirmwareRole,
    pub file_name: String,
    /// Where it was found, if anywhere.
    pub path: Option<PathBuf>,
}

/// The firmware files found for a QEMU installation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
pub struct FirmwareInfo {
    /// The `share/qemu` directory that was searched first, if one exists.
    pub share_dir: Option<PathBuf>,
    pub files: Vec<FirmwareFile>,
}

/// The files we need, per architecture and role.
pub const FIRMWARE_FILES: [(Arch, FirmwareRole, &str); 4] = [
    (Arch::Aarch64, FirmwareRole::Code, "edk2-aarch64-code.fd"),
    (Arch::Aarch64, FirmwareRole::Vars, "edk2-arm-vars.fd"),
    (Arch::X86_64, FirmwareRole::Code, "edk2-x86_64-code.fd"),
    (Arch::X86_64, FirmwareRole::Vars, "edk2-i386-vars.fd"),
];

impl FirmwareInfo {
    /// Path of a firmware file, if found.
    pub fn get(&self, arch: Arch, role: FirmwareRole) -> Option<&Path> {
        self.files
            .iter()
            .find(|f| f.arch == arch && f.role == role)
            .and_then(|f| f.path.as_deref())
    }

    /// File names that were not found.
    pub fn missing(&self) -> Vec<&str> {
        self.files
            .iter()
            .filter(|f| f.path.is_none())
            .map(|f| f.file_name.as_str())
            .collect()
    }
}

/// Candidate `share/qemu` directories for a QEMU binary: `<bin>/../share/qemu`, then the
/// same for the binary's resolved symlink target (Homebrew links into its Cellar).
pub fn share_dirs_for(binary: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut add = |bin: &Path| {
        if let Some(prefix) = bin.parent().and_then(Path::parent) {
            let d = prefix.join("share").join("qemu");
            if !out.contains(&d) {
                out.push(d);
            }
        }
    };
    add(binary);
    if let Ok(real) = std::fs::canonicalize(binary) {
        add(&real);
    }
    out
}

/// Looks for every file in [`FIRMWARE_FILES`] in the given directories (first hit wins).
pub fn locate_firmware(share_dirs: &[PathBuf]) -> FirmwareInfo {
    let files = FIRMWARE_FILES
        .iter()
        .map(|&(arch, role, name)| FirmwareFile {
            arch,
            role,
            file_name: name.to_string(),
            path: share_dirs
                .iter()
                .map(|d| d.join(name))
                .find(|p| p.is_file()),
        })
        .collect();
    FirmwareInfo {
        share_dir: share_dirs.iter().find(|d| d.is_dir()).cloned(),
        files,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_firmware_next_to_the_binary() {
        let prefix = tempfile::tempdir().unwrap();
        let bin_dir = prefix.path().join("bin");
        let share = prefix.path().join("share/qemu");
        fs::create_dir_all(&bin_dir).unwrap();
        fs::create_dir_all(&share).unwrap();
        for name in [
            "edk2-aarch64-code.fd",
            "edk2-arm-vars.fd",
            "edk2-x86_64-code.fd",
        ] {
            fs::write(share.join(name), b"fw").unwrap();
        }
        let dirs = share_dirs_for(&bin_dir.join("qemu-system-aarch64"));
        let fw = locate_firmware(&dirs);
        assert_eq!(fw.share_dir.as_deref(), Some(share.as_path()));
        assert_eq!(
            fw.get(Arch::Aarch64, FirmwareRole::Code),
            Some(share.join("edk2-aarch64-code.fd").as_path())
        );
        assert!(fw.get(Arch::X86_64, FirmwareRole::Vars).is_none());
        assert_eq!(fw.missing(), vec!["edk2-i386-vars.fd"]);
    }

    #[cfg(unix)]
    #[test]
    fn follows_symlinked_binaries_into_their_real_prefix() {
        let root = tempfile::tempdir().unwrap();
        let cellar = root.path().join("Cellar/qemu/9.2.0");
        fs::create_dir_all(cellar.join("bin")).unwrap();
        fs::create_dir_all(cellar.join("share/qemu")).unwrap();
        fs::write(cellar.join("bin/qemu-system-x86_64"), b"").unwrap();
        fs::write(cellar.join("share/qemu/edk2-x86_64-code.fd"), b"fw").unwrap();
        fs::create_dir_all(root.path().join("bin")).unwrap();
        let link = root.path().join("bin/qemu-system-x86_64");
        std::os::unix::fs::symlink(cellar.join("bin/qemu-system-x86_64"), &link).unwrap();

        let fw = locate_firmware(&share_dirs_for(&link));
        assert!(fw.get(Arch::X86_64, FirmwareRole::Code).is_some());
    }

    #[test]
    fn nothing_found_is_not_an_error() {
        let fw = locate_firmware(&[PathBuf::from("/nonexistent/share/qemu")]);
        assert_eq!(fw.share_dir, None);
        assert_eq!(fw.missing().len(), 4);
    }
}
