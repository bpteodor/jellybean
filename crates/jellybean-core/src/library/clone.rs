//! Cloning a VM, in the same phases as creating one (see [`super::create`]): stage the
//! copy's config, fill its disks without holding the library, then publish it.

use std::path::{Path, PathBuf};

use uuid::Uuid;

use super::{Bundle, HostLimits, Library, Tools, EFI_VARS_FILE};
use crate::config::{DriveKind, VmConfig};
use crate::{Error, Result};

/// A random MAC in QEMU's locally administered `52:54:00` range.
pub fn random_mac() -> String {
    let b = Uuid::new_v4().into_bytes();
    format!("52:54:00:{:02x}:{:02x}:{:02x}", b[0], b[1], b[2])
}

/// A name for a copy of `name` that no VM in `taken` uses: "X copy", "X copy 2", …
pub fn copy_name(name: &str, taken: &[String]) -> String {
    let base = format!("{name} copy");
    let free = |n: &str| !taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    if free(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|n| free(n))
        .expect("unbounded range")
}

/// The disks of `config` that live inside its bundle (the ones a clone copies).
fn bundle_disks(config: &VmConfig) -> impl Iterator<Item = &crate::config::Drive> {
    config
        .drives
        .iter()
        .filter(|d| d.kind == DriveKind::Disk && d.path.as_ref().is_some_and(|p| p.is_relative()))
}

impl Library {
    /// Phase 1 of a clone: the source bundle and a staged copy of its config with
    /// `name`, a new id and a new MAC address. Hold the library lock for this.
    pub fn stage_clone(
        &self,
        source_id: Uuid,
        name: &str,
        limits: HostLimits,
    ) -> Result<(Bundle, Bundle)> {
        let source = self.find(source_id)?;
        let mut config = source.config.clone();
        config.name = name.trim().to_owned();
        for net in &mut config.networks {
            net.mac = random_mac();
        }
        for d in bundle_disks(&source.config) {
            let path = d.resolve(&source.dir).expect("has a path");
            if !path.exists() {
                return Err(Error::NotFound(format!(
                    "Disk \"{}\" of \"{}\" is missing ({}).",
                    d.id,
                    source.config.name,
                    path.display()
                )));
            }
        }
        let staged = self.stage_vm(&config, limits)?;
        Ok((source, staged))
    }
}

/// Phase 2 of a clone: copies (or, `linked`, overlays) every disk inside the source
/// bundle, and copies the UEFI variables. ISOs and disks outside the bundle are shared.
/// `on_progress` gets 0–100, weighted by disk size. Needs no library lock.
pub fn fill_clone(
    source: &Bundle,
    staged: &mut Bundle,
    linked: bool,
    tools: &Tools,
    on_progress: &mut dyn FnMut(f32),
) -> Result<()> {
    let img = tools.qemu_img.as_ref().ok_or_else(|| {
        Error::NotFound("qemu-img was not found: install QEMU to clone VMs.".into())
    })?;
    let disks: Vec<(PathBuf, PathBuf)> = bundle_disks(&source.config)
        .map(|d| {
            (
                d.resolve(&source.dir).expect("has a path"),
                d.resolve(&staged.dir).expect("has a path"),
            )
        })
        .collect();
    let sizes: Vec<f32> = disks
        .iter()
        .map(|(src, _)| file_size(src).max(1) as f32)
        .collect();
    let total: f32 = sizes.iter().sum::<f32>().max(1.0);
    let mut done = 0.0_f32;
    on_progress(0.0);
    for ((src, dst), size) in disks.iter().zip(&sizes) {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if linked {
            img.create_overlay(dst, src)?;
        } else {
            img.convert_to_qcow2(src, dst, |p| {
                on_progress((done + size * p / 100.0) / total * 95.0)
            })?;
        }
        done += size;
        on_progress(done / total * 95.0);
    }
    let vars = source.dir.join(EFI_VARS_FILE);
    if vars.exists() {
        // The guest's boot entries live here: the clone boots the same way.
        std::fs::copy(&vars, staged.dir.join(EFI_VARS_FILE))?;
    } else {
        staged.create_efi_vars(img, &tools.firmware)?;
    }
    staged.save()?;
    on_progress(100.0);
    Ok(())
}

fn file_size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{preset, Firmware, OsKind};
    use crate::host::firmware::locate_firmware;
    use crate::library::{discard_staged, fill_staged, DiskSource};
    use crate::Arch;

    const LIMITS: HostLimits = HostLimits {
        cpus: 8,
        memory_mib: 16384,
    };

    #[test]
    fn names_and_macs() {
        assert_eq!(copy_name("Alpine", &[]), "Alpine copy");
        let taken = ["alpine copy".to_owned(), "Alpine copy 2".to_owned()];
        assert_eq!(copy_name("Alpine", &taken), "Alpine copy 3");
        let mac = random_mac();
        assert!(mac.starts_with("52:54:00:") && mac.len() == 17, "{mac}");
        assert_ne!(random_mac(), random_mac());
    }

    fn real_tools(tmp: &Path) -> Option<Tools> {
        let img = crate::disk::tests::real_qemu_img()?;
        let share = tmp.join("share");
        std::fs::create_dir_all(&share).unwrap();
        for name in ["edk2-arm-vars.fd", "edk2-i386-vars.fd"] {
            std::fs::write(share.join(name), vec![0u8; 64 * 1024]).unwrap();
        }
        Some(Tools {
            qemu_img: Some(img),
            firmware: locate_firmware(&[share]),
        })
    }

    /// A UEFI VM with one 1 GiB disk and an ISO from outside the bundle.
    fn source(lib: &Library, tools: &Tools, iso: &Path) -> Bundle {
        let mut vm = preset(Arch::X86_64, OsKind::Linux);
        vm.name = "Source".into();
        vm.system.firmware = Firmware::Uefi;
        vm.drives
            .iter_mut()
            .find(|d| d.kind == DriveKind::Cdrom)
            .unwrap()
            .path = Some(iso.to_path_buf());
        let mut staged = lib.stage_vm(&vm, LIMITS).unwrap();
        fill_staged(
            &mut staged,
            &DiskSource::New { size_gib: 1 },
            tools,
            &mut |_| {},
        )
        .unwrap();
        let e = lib.publish_staged(staged).unwrap();
        lib.find(e.config.unwrap().id).unwrap()
    }

    fn clone(lib: &Library, src: &Bundle, linked: bool, tools: &Tools) -> Result<Bundle> {
        let (source, mut staged) = lib.stage_clone(src.config.id, "Copy", LIMITS)?;
        let mut seen = Vec::new();
        let done = fill_clone(&source, &mut staged, linked, tools, &mut |p| seen.push(p))
            .and_then(|()| lib.publish_staged(staged.clone()));
        match done {
            Ok(e) => {
                assert!(seen.windows(2).all(|w| w[0] <= w[1] + 0.01), "{seen:?}");
                assert_eq!(seen.last(), Some(&100.0));
                lib.find(e.config.unwrap().id)
            }
            Err(e) => {
                discard_staged(&staged);
                Err(e)
            }
        }
    }

    #[test]
    fn full_clone_copies_disks_and_boot_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(tools) = real_tools(tmp.path()) else {
            return;
        };
        let iso = tmp.path().join("installer.iso");
        std::fs::write(&iso, "iso").unwrap();
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        let src = source(&lib, &tools, &iso);
        std::fs::write(src.dir.join(EFI_VARS_FILE), "boot entries").unwrap();

        let copy = clone(&lib, &src, false, &tools).unwrap();
        assert_ne!(copy.config.id, src.config.id);
        assert_ne!(copy.config.networks[0].mac, src.config.networks[0].mac);
        assert_eq!(copy.config.name, "Copy");
        let info = tools
            .qemu_img
            .as_ref()
            .unwrap()
            .info(&copy.dir.join("disks/disk0.qcow2"))
            .unwrap();
        assert_eq!((info.virtual_size, info.backing_file), (1 << 30, None));
        assert_eq!(
            std::fs::read_to_string(copy.dir.join(EFI_VARS_FILE)).unwrap(),
            "boot entries"
        );
        let cd = copy
            .config
            .drives
            .iter()
            .find(|d| d.kind == DriveKind::Cdrom);
        assert_eq!(
            cd.unwrap().path.as_deref(),
            Some(iso.as_path()),
            "ISOs are shared"
        );
    }

    #[test]
    fn linked_clone_overlays_the_source_disks() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(tools) = real_tools(tmp.path()) else {
            return;
        };
        let iso = tmp.path().join("installer.iso");
        std::fs::write(&iso, "iso").unwrap();
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        let src = source(&lib, &tools, &iso);
        let copy = clone(&lib, &src, true, &tools).unwrap();
        let info = tools
            .qemu_img
            .as_ref()
            .unwrap()
            .info(&copy.dir.join("disks/disk0.qcow2"))
            .unwrap();
        assert_eq!(
            std::fs::canonicalize(info.backing_file.unwrap()).unwrap(),
            std::fs::canonicalize(src.dir.join("disks/disk0.qcow2")).unwrap()
        );
    }

    #[test]
    fn a_missing_disk_or_tool_stops_the_clone_cleanly() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(tools) = real_tools(tmp.path()) else {
            return;
        };
        let iso = tmp.path().join("installer.iso");
        std::fs::write(&iso, "iso").unwrap();
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        let src = source(&lib, &tools, &iso);
        let no_img = Tools {
            qemu_img: None,
            firmware: tools.firmware.clone(),
        };
        assert!(matches!(
            clone(&lib, &src, false, &no_img),
            Err(Error::NotFound(_))
        ));
        std::fs::remove_file(src.dir.join("disks/disk0.qcow2")).unwrap();
        assert!(matches!(
            clone(&lib, &src, false, &tools),
            Err(Error::NotFound(_))
        ));
        assert_eq!(lib.list().unwrap().len(), 1, "nothing left behind");
    }
}
