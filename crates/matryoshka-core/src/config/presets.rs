//! Starting configurations per architecture and guest OS.
//!
//! The choices favour what each OS supports without extra drivers:
//! Windows gets NVMe disks; ARM VMs get USB CD-ROMs (the `virt` board has no SATA).

use super::{Drive, DriveInterface, OsKind, VmConfig};
use crate::Arch;

/// A new VM for `arch` and `os` with a fresh id and MAC, one disk (`disk0`, see
/// [`default_disk_gib`]) and an empty CD-ROM (`cd0`).
pub fn preset(arch: Arch, os: OsKind) -> VmConfig {
    let mut vm = VmConfig::new(default_name(arch, os), arch, os);
    let s = &mut vm.system;
    let (cores, memory_mib) = match os {
        OsKind::Windows => (4, 4096),
        OsKind::Linux | OsKind::Other => (2, 2048),
    };
    s.cores = cores;
    s.memory_mib = memory_mib;

    let disk_if = match (arch, os) {
        (_, OsKind::Linux) => DriveInterface::Virtio,
        (_, OsKind::Windows) | (Arch::Aarch64, OsKind::Other) => DriveInterface::Nvme,
        (Arch::X86_64, OsKind::Other) => DriveInterface::Sata,
    };
    let cd_if = match arch {
        Arch::Aarch64 => DriveInterface::Usb,
        Arch::X86_64 => DriveInterface::Sata,
    };
    vm.drives = vec![
        Drive::new_disk("disk0", disk_if),
        Drive::new_cdrom("cd0", cd_if),
    ];

    vm.display.device = match (arch, os) {
        // Windows on ARM has no in-box virtio-gpu driver; ramfb gives a framebuffer.
        (Arch::Aarch64, OsKind::Windows) => "ramfb",
        (Arch::Aarch64, _) => "virtio-gpu-pci",
        (Arch::X86_64, OsKind::Linux) => "virtio-vga",
        (Arch::X86_64, _) => "VGA",
    }
    .to_string();

    vm.network.nic_model = match (arch, os) {
        // e1000e has in-box drivers on x86 Windows and most other x86 systems.
        (Arch::X86_64, OsKind::Windows | OsKind::Other) => "e1000e",
        _ => "virtio-net-pci",
    }
    .to_string();
    vm
}

/// Suggested size of the first disk, in GiB.
pub fn default_disk_gib(os: OsKind) -> u32 {
    match os {
        OsKind::Windows => 64,
        OsKind::Linux => 32,
        OsKind::Other => 16,
    }
}

fn default_name(arch: Arch, os: OsKind) -> String {
    let os = match os {
        OsKind::Linux => "Linux",
        OsKind::Windows => "Windows",
        OsKind::Other => "Other",
    };
    let arch = match arch {
        Arch::Aarch64 => "ARM",
        Arch::X86_64 => "x86",
    };
    format!("{os} {arch}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::validate_with;

    /// The preset with its random parts fixed, for snapshots.
    fn stable(arch: Arch, os: OsKind) -> VmConfig {
        let mut vm = preset(arch, os);
        vm.id = uuid::Uuid::nil();
        vm.network.mac = "52:54:00:00:00:00".into();
        vm
    }

    #[test]
    fn presets_snapshot() {
        for arch in Arch::ALL {
            for os in OsKind::ALL {
                let name = format!("preset_{arch:?}_{os:?}").to_lowercase();
                insta::assert_json_snapshot!(name, stable(arch, os));
            }
        }
    }

    #[test]
    fn presets_are_valid_on_a_modest_host() {
        for arch in Arch::ALL {
            for os in OsKind::ALL {
                let issues = validate_with(&preset(arch, os), 4, 8192);
                assert!(issues.is_empty(), "{arch:?} {os:?}: {issues:?}");
            }
        }
    }

    #[test]
    fn presets_get_fresh_ids() {
        assert_ne!(
            preset(Arch::Aarch64, OsKind::Linux).id,
            preset(Arch::Aarch64, OsKind::Linux).id
        );
    }
}
