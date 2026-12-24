//! The VM configuration model, stored as `vm.toml` in each bundle.

use serde::{Deserialize, Serialize};
use specta::Type;
use uuid::Uuid;

use crate::Arch;

mod devices;
mod drives;
mod presets;
mod system;
mod validate;

pub use devices::{
    random_mac, DisplayConfig, KeyboardInput, NetworkConfig, NetworkMode, PortForward, Protocol,
    SharedDir, DEFAULT_KEYBOARD_LAYOUT, KEYBOARD_LAYOUTS, MAX_NETWORKS,
};
pub use drives::{to_stored_path, Drive, DriveInterface, DriveKind};
pub use presets::{default_disk_gib, default_nic_model, fit_to_firmware, preset};
pub use system::{AccelPref, Firmware, SystemConfig};
pub use validate::{is_valid, max_memory_mib, validate_with, Issue, Severity, MIN_MEMORY_MIB};

/// The `vm.toml` schema version this build writes and understands.
pub const SCHEMA_VERSION: u32 = 2;

/// The guest operating system family. Picks presets and a few device defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum OsKind {
    Linux,
    Windows,
    Other,
}

impl OsKind {
    pub const ALL: [OsKind; 3] = [OsKind::Linux, OsKind::Windows, OsKind::Other];
}

/// One virtual machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct VmConfig {
    pub schema_version: u32,
    pub id: Uuid,
    pub name: String,
    pub arch: Arch,
    pub os: OsKind,
    #[serde(default)]
    pub notes: String,
    /// Name of a built-in icon; `None` means the default for `os`.
    #[serde(default)]
    pub icon: Option<String>,
    pub system: SystemConfig,
    #[serde(default)]
    pub drives: Vec<Drive>,
    #[serde(default)]
    pub display: DisplayConfig,
    /// The network cards, in PCI order (`net0`, `net1`, …). Empty: no network.
    #[serde(default)]
    pub networks: Vec<NetworkConfig>,
    #[serde(default)]
    pub shared_dirs: Vec<SharedDir>,
}

impl VmConfig {
    /// A new VM with a fresh id and default settings.
    pub fn new(name: impl Into<String>, arch: Arch, os: OsKind) -> VmConfig {
        VmConfig {
            schema_version: SCHEMA_VERSION,
            id: Uuid::new_v4(),
            name: name.into(),
            arch,
            os,
            notes: String::new(),
            icon: None,
            system: SystemConfig::default_for(arch),
            drives: Vec::new(),
            display: DisplayConfig::default_for(arch),
            networks: vec![NetworkConfig::default()],
            shared_dirs: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_vm_has_current_schema_and_unique_id() {
        let a = VmConfig::new("a", Arch::Aarch64, OsKind::Linux);
        let b = VmConfig::new("b", Arch::X86_64, OsKind::Windows);
        assert_eq!(a.schema_version, SCHEMA_VERSION);
        assert_ne!(a.id, b.id);
        assert!(a.notes.is_empty() && a.icon.is_none());
    }

    #[test]
    fn json_round_trip() {
        let vm = VmConfig::new("Debian", Arch::Aarch64, OsKind::Linux);
        let json = serde_json::to_string(&vm).unwrap();
        assert!(json.contains("\"os\":\"linux\""), "{json}");
        let back: VmConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, vm);
    }

    #[test]
    fn notes_and_icon_are_optional() {
        let json = r#"{"schema_version":2,"id":"6f1c1a52-6f0e-4c8e-9a51-1c2d3e4f5a6b",
            "name":"x","arch":"x86_64","os":"other",
            "system":{"machine":"q35","cpu_model":"max","cores":1,"memory_mib":512,"firmware":"bios"}}"#;
        let vm: VmConfig = serde_json::from_str(json).unwrap();
        assert_eq!(vm.notes, "");
        assert_eq!(vm.icon, None);
    }
}
