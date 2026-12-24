//! Starting configurations per architecture and guest OS.
//!
//! The choices favour what each OS supports without extra drivers:
//! x86 Windows gets an AHCI disk, ARM Windows NVMe; ARM VMs get USB CD-ROMs (the `virt`
//! board has no SATA).
//! Windows also gets what Windows 11 setup checks for: a TPM 2.0 and Secure Boot. Where
//! the host's firmware has no Secure Boot build (ARM with Homebrew's QEMU) the wizard
//! turns Secure Boot off again.

use super::{Drive, DriveInterface, OsKind, VmConfig};
use crate::host::FirmwareInfo;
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
    if os == OsKind::Windows {
        s.tpm = true;
        s.secure_boot = true;
        // Every CPU feature: Windows checks for more than the lean emulated model has.
        s.cpu_model = "max".to_string();
    }

    let disk_if = match (arch, os) {
        (_, OsKind::Linux) => DriveInterface::Virtio,
        // x86 Windows: AHCI, the most widely supported (VirtIO is faster once the
        // virtio-win drivers are in). The ARM `virt` board has no SATA: NVMe there.
        (Arch::X86_64, OsKind::Windows | OsKind::Other) => DriveInterface::Sata,
        (Arch::Aarch64, OsKind::Windows | OsKind::Other) => DriveInterface::Nvme,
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

    for net in &mut vm.networks {
        net.nic_model = default_nic_model(arch, os).to_string();
    }
    vm
}

/// The network card model a new card gets for this guest.
pub fn default_nic_model(arch: Arch, os: OsKind) -> &'static str {
    match (arch, os) {
        // e1000e has in-box drivers on x86 Windows and most other x86 systems.
        (Arch::X86_64, OsKind::Windows | OsKind::Other) => "e1000e",
        _ => "virtio-net-pci",
    }
}

/// Turns off what the host's firmware cannot do: Secure Boot without a Secure Boot
/// build for the VM's architecture.
pub fn fit_to_firmware(vm: &mut VmConfig, firmware: &FirmwareInfo) {
    if vm.system.secure_boot && !firmware.secure_boot(vm.arch) {
        vm.system.secure_boot = false;
    }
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
        for net in &mut vm.networks {
            net.mac = "52:54:00:00:00:00".into();
        }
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
    fn x86_windows_is_q35_ahci_e1000e() {
        let w = preset(Arch::X86_64, OsKind::Windows);
        assert_eq!(w.system.machine, "q35");
        assert_eq!(w.drives[0].interface, DriveInterface::Sata);
        assert_eq!(w.drives[1].interface, DriveInterface::Sata);
        assert_eq!(w.networks.len(), 1);
        assert_eq!(w.networks[0].nic_model, "e1000e");
        assert_eq!(
            preset(Arch::Aarch64, OsKind::Windows).drives[0].interface,
            DriveInterface::Nvme
        );
    }

    #[test]
    fn windows_gets_tpm_and_secure_boot() {
        for arch in Arch::ALL {
            let w = preset(arch, OsKind::Windows).system;
            assert!(w.tpm && w.secure_boot, "{arch:?}");
            let l = preset(arch, OsKind::Linux).system;
            assert!(!l.tpm && !l.secure_boot, "{arch:?}");
        }
    }

    #[test]
    fn secure_boot_only_where_the_firmware_has_it() {
        let fw = crate::qemu::args::tests::firmware(); // x86 Secure Boot only, like Homebrew
        let mut arm = preset(Arch::Aarch64, OsKind::Windows);
        fit_to_firmware(&mut arm, fw);
        assert!(!arm.system.secure_boot && arm.system.tpm);
        let mut x86 = preset(Arch::X86_64, OsKind::Windows);
        fit_to_firmware(&mut x86, fw);
        assert!(x86.system.secure_boot);
    }

    #[test]
    fn presets_get_fresh_ids() {
        assert_ne!(
            preset(Arch::Aarch64, OsKind::Linux).id,
            preset(Arch::Aarch64, OsKind::Linux).id
        );
    }
}
