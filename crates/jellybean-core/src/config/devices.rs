//! Display, network and shared-folder sections.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::Arch;

/// The `[display]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DisplayConfig {
    /// QEMU display device, e.g. `virtio-gpu-pci`, `virtio-vga` or `ramfb`.
    pub device: String,
    /// Expose the screen over VNC (needed for the console in M5). Off = headless.
    pub vnc: bool,
    /// The guest's keyboard layout, as a QEMU keymap name (`en-us`, `de`, `fr`, …; see
    /// [`KEYBOARD_LAYOUTS`]). QEMU uses it to turn typed characters into keys.
    #[serde(default = "default_keyboard_layout")]
    pub keyboard_layout: String,
    /// What the console sends for each key press.
    #[serde(default)]
    pub keyboard_input: KeyboardInput,
}

/// What the console sends to the guest for a key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardInput {
    /// The key's position (scancode): the guest's own layout decides the character. Best
    /// when the guest's layout matches the Mac's.
    #[default]
    Physical,
    /// The character typed on the Mac; QEMU picks the keys that make it on
    /// `keyboard_layout`. For a guest whose layout differs from the Mac's.
    Characters,
}

/// The keymaps QEMU ships (`share/qemu/keymaps`), as `(name, label)`.
pub const KEYBOARD_LAYOUTS: &[(&str, &str)] = &[
    ("ar", "Arabic"),
    ("bepo", "French (BÉPO)"),
    ("cz", "Czech"),
    ("da", "Danish"),
    ("de", "German"),
    ("de-ch", "German (Switzerland)"),
    ("en-gb", "English (UK)"),
    ("en-us", "English (US)"),
    ("es", "Spanish"),
    ("et", "Estonian"),
    ("fi", "Finnish"),
    ("fo", "Faroese"),
    ("fr", "French"),
    ("fr-be", "French (Belgium)"),
    ("fr-ca", "French (Canada)"),
    ("fr-ch", "French (Switzerland)"),
    ("hr", "Croatian"),
    ("hu", "Hungarian"),
    ("is", "Icelandic"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("lt", "Lithuanian"),
    ("lv", "Latvian"),
    ("mk", "Macedonian"),
    ("nl", "Dutch"),
    ("no", "Norwegian"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("pt-br", "Portuguese (Brazil)"),
    ("ru", "Russian"),
    ("sl", "Slovenian"),
    ("sv", "Swedish"),
    ("th", "Thai"),
    ("tr", "Turkish"),
];

/// QEMU's own default keymap.
pub const DEFAULT_KEYBOARD_LAYOUT: &str = "en-us";

fn default_keyboard_layout() -> String {
    DEFAULT_KEYBOARD_LAYOUT.to_string()
}

impl DisplayConfig {
    pub fn default_for(arch: Arch) -> DisplayConfig {
        let device = match arch {
            Arch::Aarch64 => "virtio-gpu-pci",
            Arch::X86_64 => "virtio-vga",
        };
        DisplayConfig {
            device: device.to_string(),
            vnc: true,
            keyboard_layout: default_keyboard_layout(),
            keyboard_input: KeyboardInput::Physical,
        }
    }
}

impl Default for DisplayConfig {
    fn default() -> Self {
        DisplayConfig::default_for(Arch::Aarch64)
    }
}

/// How the guest reaches the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum NetworkMode {
    /// QEMU user-mode NAT (slirp): no host setup needed.
    #[default]
    User,
    /// vmnet "shared" through the socket_vmnet daemon (experimental): the guest gets an
    /// address on a NAT network the Mac can reach (192.168.105.x by default).
    VmnetShared,
    /// vmnet "bridged" to `bridge_interface` through socket_vmnet (experimental): the guest
    /// joins the Mac's LAN.
    VmnetBridged,
}

impl NetworkMode {
    /// Goes through socket_vmnet (no port forwards: the guest has its own address).
    pub fn is_vmnet(self) -> bool {
        matches!(self, NetworkMode::VmnetShared | NetworkMode::VmnetBridged)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    #[default]
    Tcp,
    Udp,
}

/// Forward `host_port` on the host to `guest_port` in the guest (user mode only).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PortForward {
    #[serde(default)]
    pub protocol: Protocol,
    pub host_port: u16,
    pub guest_port: u16,
}

/// The most network cards a VM can have.
pub const MAX_NETWORKS: usize = 8;

/// One network card: an entry of `[[networks]]`. A VM without cards has no network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct NetworkConfig {
    #[serde(default)]
    pub mode: NetworkMode,
    /// QEMU NIC device, e.g. `virtio-net-pci` or `e1000e`.
    pub nic_model: String,
    /// `52:54:00:xx:xx:xx`. Kept stable so the guest keeps its DHCP lease.
    pub mac: String,
    #[serde(default)]
    pub port_forwards: Vec<PortForward>,
    /// Host interface for [`NetworkMode::VmnetBridged`], e.g. `en0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge_interface: Option<String>,
    /// The shared network for [`NetworkMode::VmnetShared`], by name (Preferences → Network);
    /// `None` is `default`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared_network: Option<String>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        NetworkConfig {
            mode: NetworkMode::User,
            nic_model: "virtio-net-pci".to_string(),
            mac: random_mac(),
            port_forwards: Vec::new(),
            bridge_interface: None,
            shared_network: None,
        }
    }
}

/// A random MAC address in QEMU's `52:54:00` range.
pub fn random_mac() -> String {
    let b = uuid::Uuid::new_v4().into_bytes();
    format!("52:54:00:{:02x}:{:02x}:{:02x}", b[0], b[1], b[2])
}

/// A host folder shared with the guest (virtio-9p / virtiofs, M6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct SharedDir {
    pub host_path: PathBuf,
    /// Mount tag the guest uses.
    pub tag: String,
    #[serde(default)]
    pub read_only: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_device_per_arch() {
        assert_eq!(
            DisplayConfig::default_for(Arch::Aarch64).device,
            "virtio-gpu-pci"
        );
        assert_eq!(
            DisplayConfig::default_for(Arch::X86_64).device,
            "virtio-vga"
        );
        assert!(DisplayConfig::default().vnc);
    }

    #[test]
    fn network_default_is_user_nat_with_qemu_mac() {
        let n = NetworkConfig::default();
        assert_eq!(n.mode, NetworkMode::User);
        assert_eq!(n.nic_model, "virtio-net-pci");
        assert!(n.port_forwards.is_empty());
        assert!(n.mac.starts_with("52:54:00:"), "{}", n.mac);
        assert_eq!(n.mac.len(), 17);
    }

    #[test]
    fn vmnet_modes_serialize_snake_case() {
        let n: NetworkConfig = toml::from_str(
            "mode = \"vmnet_bridged\"\nnic_model = \"virtio-net-pci\"\nmac = \"52:54:00:00:00:01\"\nbridge_interface = \"en0\"",
        )
        .unwrap();
        assert_eq!(n.mode, NetworkMode::VmnetBridged);
        assert_eq!(n.bridge_interface.as_deref(), Some("en0"));
        assert!(n.mode.is_vmnet() && NetworkMode::VmnetShared.is_vmnet());
        assert!(!NetworkMode::User.is_vmnet());
        // Older files have no interface; it is not written when unset.
        let plain = toml::to_string(&NetworkConfig::default()).unwrap();
        assert!(!plain.contains("bridge_interface"), "{plain}");
    }

    #[test]
    fn macs_differ() {
        assert_ne!(random_mac(), random_mac());
    }

    #[test]
    fn port_forward_protocol_defaults_to_tcp() {
        let p: PortForward = serde_json::from_str(r#"{"host_port":2222,"guest_port":22}"#).unwrap();
        assert_eq!(p.protocol, Protocol::Tcp);
    }
}
