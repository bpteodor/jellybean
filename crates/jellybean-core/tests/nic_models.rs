//! The network card each preset gets (M6.2.2): VirtIO by default. On x86_64, Windows
//! (its installer has no VirtIO driver) and "Other" (unknown OSes are likelier to carry
//! an Intel driver) get an e1000e. ARM guests always get VirtIO: there is no PCI e1000e
//! driver to count on there either way.

use jellybean_core::config::preset;
use jellybean_core::{Arch, OsKind};

#[test]
fn nic_model_per_preset() {
    let cases = [
        (Arch::X86_64, OsKind::Linux, "virtio-net-pci"),
        (Arch::X86_64, OsKind::Windows, "e1000e"),
        (Arch::X86_64, OsKind::Other, "e1000e"),
        (Arch::Aarch64, OsKind::Linux, "virtio-net-pci"),
        (Arch::Aarch64, OsKind::Windows, "virtio-net-pci"),
        (Arch::Aarch64, OsKind::Other, "virtio-net-pci"),
    ];
    let wrong: Vec<_> = cases
        .iter()
        .filter_map(|&(arch, os, want)| {
            let got = preset(arch, os).networks[0].nic_model.clone();
            (got != want).then(|| format!("{arch:?} {os:?}: {got} (want {want})"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Every preset NIC is a device the args builder passes straight to `-device`.
#[test]
fn nic_models_are_plain_device_names() {
    for arch in [Arch::X86_64, Arch::Aarch64] {
        for os in [OsKind::Linux, OsKind::Windows, OsKind::Other] {
            let nic = preset(arch, os).networks[0].nic_model.clone();
            assert!(
                nic.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
                "{nic}"
            );
        }
    }
}
