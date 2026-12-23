//! Locating the UEFI (edk2) firmware that ships with QEMU, under `<qemu prefix>/share/qemu`.
//! Missing firmware is reported as a warning, never as an error.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;

use crate::Arch;

/// Whether a firmware file is the read-only code image or the per-VM variable store template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum FirmwareRole {
    Code,
    Vars,
    /// Code image built with Secure Boot (optional).
    SecureCode,
    /// Variable store template with Secure Boot keys already enrolled (optional).
    SecureVars,
}

/// One firmware file Jellybean looks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct FirmwareFile {
    pub arch: Arch,
    pub role: FirmwareRole,
    pub file_name: String,
    /// Where it was found, if anywhere.
    pub path: Option<PathBuf>,
    /// Nice to have (Secure Boot); its absence is not a problem.
    pub optional: bool,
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

/// Optional Secure Boot files, with the names they go by in QEMU's own build and in
/// common distribution packages (first found wins). Homebrew's QEMU ships only the x86
/// secure code; nobody ships enrolled vars for it.
pub const OPTIONAL_FIRMWARE_FILES: [(Arch, FirmwareRole, &[&str]); 4] = [
    (
        Arch::Aarch64,
        FirmwareRole::SecureCode,
        &["edk2-aarch64-secure-code.fd"],
    ),
    (
        Arch::Aarch64,
        FirmwareRole::SecureVars,
        &["edk2-aarch64-secure-vars.fd", "edk2-arm-secure-vars.fd"],
    ),
    (
        Arch::X86_64,
        FirmwareRole::SecureCode,
        &["edk2-x86_64-secure-code.fd"],
    ),
    (
        Arch::X86_64,
        FirmwareRole::SecureVars,
        &[
            "edk2-x86_64-secure-vars.fd",
            "edk2-i386-secure-vars.fd",
            "OVMF_VARS_4M.ms.fd",
        ],
    ),
];

impl FirmwareInfo {
    /// Path of a firmware file, if found.
    pub fn get(&self, arch: Arch, role: FirmwareRole) -> Option<&Path> {
        self.files
            .iter()
            .find(|f| f.arch == arch && f.role == role)
            .and_then(|f| f.path.as_deref())
    }

    /// Secure Boot is possible for `arch` (a Secure Boot code image exists).
    pub fn secure_boot(&self, arch: Arch) -> bool {
        self.get(arch, FirmwareRole::SecureCode).is_some()
    }

    /// Required file names that were not found.
    pub fn missing(&self) -> Vec<&str> {
        self.files
            .iter()
            .filter(|f| f.path.is_none() && !f.optional)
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

/// The firmware of the QEMU installation in `binaries` (file lookups only: cheap).
pub fn firmware_for(binaries: &super::QemuBinaries) -> FirmwareInfo {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for d in Arch::ALL
        .iter()
        .filter_map(|&a| binaries.system(a))
        .flat_map(share_dirs_for)
    {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    locate_firmware(&dirs)
}

/// Looks for every file in [`FIRMWARE_FILES`] and [`OPTIONAL_FIRMWARE_FILES`] in the
/// given directories (first hit wins).
pub fn locate_firmware(share_dirs: &[PathBuf]) -> FirmwareInfo {
    let find = |name: &str| {
        share_dirs
            .iter()
            .map(|d| d.join(name))
            .find(|p| p.is_file())
    };
    let mut files: Vec<FirmwareFile> = FIRMWARE_FILES
        .iter()
        .map(|&(arch, role, name)| FirmwareFile {
            arch,
            role,
            file_name: name.to_string(),
            path: find(name),
            optional: false,
        })
        .collect();
    for &(arch, role, names) in &OPTIONAL_FIRMWARE_FILES {
        let hit = names.iter().find_map(|n| find(n).map(|p| (*n, p)));
        files.push(FirmwareFile {
            arch,
            role,
            file_name: hit.as_ref().map_or(names[0], |h| h.0).to_string(),
            path: hit.map(|h| h.1),
            optional: true,
        });
    }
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
        assert!(!fw.secure_boot(Arch::X86_64));
    }

    #[test]
    fn optional_secure_boot_files_by_any_known_name() {
        let share = tempfile::tempdir().unwrap();
        fs::write(share.path().join("edk2-x86_64-secure-code.fd"), b"fw").unwrap();
        fs::write(share.path().join("OVMF_VARS_4M.ms.fd"), b"vars").unwrap();
        let fw = locate_firmware(&[share.path().to_path_buf()]);
        assert!(fw.secure_boot(Arch::X86_64));
        assert!(!fw.secure_boot(Arch::Aarch64));
        assert_eq!(
            fw.get(Arch::X86_64, FirmwareRole::SecureVars),
            Some(share.path().join("OVMF_VARS_4M.ms.fd").as_path())
        );
        // Optional files never count as missing.
        assert_eq!(fw.missing().len(), 4);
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
