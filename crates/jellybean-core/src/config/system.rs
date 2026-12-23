//! CPU, memory, machine type and firmware.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::Arch;

/// Boot firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Firmware {
    /// edk2 UEFI (both arches).
    Uefi,
    /// SeaBIOS (x86 only).
    Bios,
}

/// Which accelerator to ask QEMU for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum AccelPref {
    /// The hypervisor when the guest can use it, else TCG.
    #[default]
    Auto,
    /// Require the hypervisor; refuse to start without it.
    Native,
    /// Always emulate with TCG.
    Tcg,
}

/// The `[system]` section of `vm.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct SystemConfig {
    /// QEMU `-machine` type, e.g. `virt` or `q35`.
    pub machine: String,
    /// QEMU `-cpu` model, e.g. `host`, `max` or `cortex-a72`.
    pub cpu_model: String,
    pub cores: u32,
    pub memory_mib: u32,
    pub firmware: Firmware,
    #[serde(default)]
    pub accel_pref: AccelPref,
    /// A software TPM 2.0 (swtpm), needed by Windows 11.
    #[serde(default)]
    pub tpm: bool,
    /// Boot with the Secure Boot build of the UEFI firmware (UEFI only).
    #[serde(default)]
    pub secure_boot: bool,
}

impl SystemConfig {
    /// Reasonable defaults for a new VM of `arch`: 2 cores, 2 GiB, UEFI.
    pub fn default_for(arch: Arch) -> SystemConfig {
        let machine = match arch {
            Arch::Aarch64 => "virt",
            Arch::X86_64 => "q35",
        };
        SystemConfig {
            machine: machine.to_string(),
            // `max` works under both TCG and hypervisors; the engine may pick `host` when native.
            cpu_model: "max".to_string(),
            cores: 2,
            memory_mib: 2048,
            firmware: Firmware::Uefi,
            accel_pref: AccelPref::Auto,
            tpm: false,
            secure_boot: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_per_arch() {
        assert_eq!(SystemConfig::default_for(Arch::Aarch64).machine, "virt");
        let x86 = SystemConfig::default_for(Arch::X86_64);
        assert_eq!(x86.machine, "q35");
        assert_eq!(x86.firmware, Firmware::Uefi);
        assert_eq!(x86.accel_pref, AccelPref::Auto);
        assert_eq!((x86.cores, x86.memory_mib), (2, 2048));
    }

    #[test]
    fn accel_pref_defaults_to_auto_when_missing() {
        let json =
            r#"{"machine":"virt","cpu_model":"max","cores":1,"memory_mib":512,"firmware":"uefi"}"#;
        let s: SystemConfig = serde_json::from_str(json).unwrap();
        assert_eq!(s.accel_pref, AccelPref::Auto);
        assert!(!s.tpm);
    }
}
