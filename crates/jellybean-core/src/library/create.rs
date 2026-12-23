//! Creating a VM in three phases, so a long disk import doesn't hold the library:
//!
//! 1. [`Library::stage_vm`] validates the config and makes a hidden staging folder in the
//!    library root (`.creating-<uuid>`, not a `*.jellybean` folder, so it is never listed);
//! 2. [`fill_staged`] creates or imports the disk and the UEFI variables there, reporting
//!    progress — this needs no lock;
//! 3. [`Library::publish_staged`] moves the finished folder to `<name>.jellybean`.
//!
//! On any failure [`discard_staged`] removes the staging folder, so nothing is left behind.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use specta::Type;
use uuid::Uuid;

use super::ops::{check, entry};
use super::{bundle_dir, sanitize_name, Bundle, HostLimits, Library, Tools, VmEntry, SUBDIRS};
use crate::config::{Drive, DriveInterface, DriveKind, Firmware, VmConfig, SCHEMA_VERSION};
use crate::{Error, Result};

/// Prefix of staging folders in the library root.
pub const STAGING_PREFIX: &str = ".creating-";

/// Where a new VM's main disk comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DiskSource {
    /// A new empty qcow2 disk of this size.
    New { size_gib: u32 },
    /// A copy of an existing image (raw, qcow2, vmdk, vdi, vhdx…), converted to qcow2.
    /// The original is left untouched.
    Import { path: PathBuf },
    /// No disk yet: disk drives without an image are dropped.
    None,
}

impl Library {
    /// Phase 1: checks `config` and writes it to a new staging folder. The VM gets a fresh
    /// id. Hold the library lock for this.
    pub fn stage_vm(&self, config: &VmConfig, limits: HostLimits) -> Result<Bundle> {
        let mut config = config.clone();
        config.id = Uuid::new_v4();
        config.schema_version = SCHEMA_VERSION;
        if sanitize_name(&config.name).is_empty() {
            return Err(Error::InvalidConfig("Give the VM a name.".into()));
        }
        check(&config, limits)?;
        let dir = self.root.join(format!("{STAGING_PREFIX}{}", config.id));
        std::fs::create_dir(&dir)?;
        let bundle = Bundle { dir, config };
        let made = SUBDIRS
            .iter()
            .try_for_each(|sub| std::fs::create_dir(bundle.dir.join(sub)))
            .map_err(Error::from)
            .and_then(|()| bundle.save());
        if let Err(e) = made {
            discard_staged(&bundle);
            return Err(e);
        }
        Ok(bundle)
    }

    /// Phase 3: moves a filled staging folder to `<name>.jellybean` (or `<name> 2`, … when
    /// taken) and stores the name used. Hold the library lock for this. On failure the
    /// staging folder is left for the caller to discard.
    pub fn publish_staged(&self, mut staged: Bundle) -> Result<VmEntry> {
        let base = sanitize_name(&staged.config.name);
        for n in 1.. {
            let name = if n == 1 {
                base.clone()
            } else {
                format!("{base} {n}")
            };
            let dir = bundle_dir(&self.root, &name);
            // `rename` would replace an empty folder: never move onto anything.
            if dir.symlink_metadata().is_ok() {
                continue;
            }
            std::fs::rename(&staged.dir, &dir)?;
            staged.dir = dir;
            if staged.config.name != name {
                staged.config.name = name;
                staged.save()?;
            }
            return Ok(entry(staged));
        }
        unreachable!("unbounded range")
    }

    /// Removes staging folders left by an interrupted create (e.g. the app was killed).
    /// Returns how many were removed.
    pub fn clean_staging(&self) -> usize {
        let Ok(items) = std::fs::read_dir(&self.root) else {
            return 0;
        };
        items
            .filter_map(|i| i.ok())
            .filter(|i| i.file_name().to_string_lossy().starts_with(STAGING_PREFIX))
            .filter(|i| i.path().is_dir() && std::fs::remove_dir_all(i.path()).is_ok())
            .count()
    }
}

/// Removes a staging folder (after a failure). Never touches anything else.
pub fn discard_staged(staged: &Bundle) {
    let is_staging = staged
        .dir
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with(STAGING_PREFIX));
    if is_staging {
        let _ = std::fs::remove_dir_all(&staged.dir);
    }
}

/// Phase 2: gives the staged VM its disk and, for UEFI, its variable store, then saves.
/// `on_progress` gets 0–100 for this phase. Needs no library lock.
///
/// Disk drives that point into the bundle but have no image yet are the ones to fill:
/// [`DiskSource::New`] creates each of them; [`DiskSource::Import`] converts the source
/// into the first one (or a new `virtio` disk if there is none) and drops the others;
/// [`DiskSource::None`] drops them.
pub fn fill_staged(
    staged: &mut Bundle,
    source: &DiskSource,
    tools: &Tools,
    on_progress: &mut dyn FnMut(f32),
) -> Result<()> {
    let dir = staged.dir.clone();
    let missing = |d: &Drive| {
        d.kind == DriveKind::Disk
            && d.path.as_ref().is_some_and(|p| p.is_relative())
            && d.resolve(&dir).is_some_and(|p| !p.exists())
    };
    let need_img = |what: &str| {
        tools.qemu_img.as_ref().ok_or_else(|| {
            Error::NotFound(format!("qemu-img was not found: install QEMU to {what}."))
        })
    };
    on_progress(0.0);
    match source {
        DiskSource::New { size_gib } => {
            let to_create: Vec<Drive> = staged
                .config
                .drives
                .iter()
                .filter(|d| missing(d))
                .cloned()
                .collect();
            if !to_create.is_empty() {
                let img = need_img("create disks")?;
                for d in to_create {
                    img.create_qcow2(&d.resolve(&dir).expect("has a path"), *size_gib)?;
                }
            }
        }
        DiskSource::Import { path } => {
            let img = need_img("import disks")?;
            if !path.is_file() {
                return Err(Error::NotFound(format!(
                    "The disk image {} was not found.",
                    path.display()
                )));
            }
            let target = match staged.config.drives.iter().find(|d| missing(d)) {
                Some(d) => d.id.clone(),
                None => {
                    let d = Drive::new_disk(staged.next_drive_id("disk"), DriveInterface::Virtio);
                    let id = d.id.clone();
                    staged.config.drives.insert(0, d);
                    id
                }
            };
            staged
                .config
                .drives
                .retain(|d| d.id == target || !missing(d));
            let drive = staged
                .config
                .drives
                .iter()
                .find(|d| d.id == target)
                .expect("kept above");
            let dst = drive.resolve(&dir).expect("new disks have a path");
            // Conversion is the long part: 0–90 %.
            img.convert_to_qcow2(path, &dst, |p| on_progress(p * 0.9))?;
        }
        DiskSource::None => staged.config.drives.retain(|d| !missing(d)),
    }
    on_progress(90.0);
    match &tools.qemu_img {
        Some(img) => {
            staged.create_efi_vars(img, &tools.firmware)?;
        }
        None if staged.config.system.firmware == Firmware::Uefi => {
            return Err(Error::NotFound(
                "qemu-img was not found: install QEMU to create UEFI VMs.".into(),
            ));
        }
        None => {}
    }
    on_progress(97.0);
    staged.save()?;
    on_progress(100.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{preset, OsKind};
    use crate::host::firmware::locate_firmware;
    use crate::Arch;

    const LIMITS: HostLimits = HostLimits {
        cpus: 8,
        memory_mib: 16384,
    };

    fn no_tools() -> Tools {
        Tools {
            qemu_img: None,
            firmware: locate_firmware(&[]),
        }
    }

    fn real_tools(tmp: &std::path::Path) -> Option<Tools> {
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

    fn bios_vm(name: &str) -> VmConfig {
        let mut vm = preset(Arch::X86_64, OsKind::Linux);
        vm.name = name.into();
        vm.system.firmware = Firmware::Bios;
        vm
    }

    fn create(lib: &Library, vm: &VmConfig, src: &DiskSource, tools: &Tools) -> Result<VmEntry> {
        let mut staged = lib.stage_vm(vm, LIMITS)?;
        let mut seen = Vec::new();
        let done = fill_staged(&mut staged, src, tools, &mut |p| seen.push(p))
            .and_then(|()| lib.publish_staged(staged.clone()));
        if done.is_err() {
            discard_staged(&staged);
        } else {
            assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
            assert_eq!(seen.last(), Some(&100.0));
        }
        done
    }

    #[test]
    fn staging_is_hidden_and_published_under_a_free_name() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path()).unwrap();
        std::fs::create_dir(tmp.path().join("Box.jellybean")).unwrap(); // taken (empty)
        let mut staged = lib.stage_vm(&bios_vm("Box"), LIMITS).unwrap();
        assert!(staged
            .dir
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(STAGING_PREFIX));
        let listed: Vec<_> = lib
            .list()
            .unwrap()
            .into_iter()
            .map(|e| e.folder_name)
            .collect();
        assert_eq!(listed, ["Box"], "staging folders are not listed");

        fill_staged(&mut staged, &DiskSource::None, &no_tools(), &mut |_| {}).unwrap();
        let e = lib.publish_staged(staged).unwrap();
        assert_eq!(e.folder_name, "Box 2");
        let cfg = e.config.unwrap();
        assert_eq!(cfg.name, "Box 2");
        assert!(
            cfg.drives.iter().all(|d| d.kind != DriveKind::Disk),
            "no disk"
        );
        assert_eq!(
            lib.get(cfg.id).unwrap().path,
            tmp.path().join("Box 2.jellybean")
        );
        assert!(tmp
            .path()
            .join("Box.jellybean")
            .read_dir()
            .unwrap()
            .next()
            .is_none());
    }

    #[test]
    fn a_failed_fill_leaves_nothing_behind() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path()).unwrap();
        let src = DiskSource::Import {
            path: tmp.path().join("missing.vmdk"),
        };
        // No qemu-img, then a missing file: either way the folder goes.
        let e = create(&lib, &bios_vm("Gone"), &src, &no_tools()).unwrap_err();
        assert!(matches!(e, Error::NotFound(_)), "{e:?}");
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    #[test]
    fn invalid_configs_are_refused_before_anything_is_written() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path()).unwrap();
        let mut vm = bios_vm("Big");
        vm.system.cores = 64;
        assert!(matches!(
            lib.stage_vm(&vm, LIMITS),
            Err(Error::InvalidConfig(_))
        ));
        assert!(matches!(
            lib.stage_vm(&bios_vm("  "), LIMITS),
            Err(Error::InvalidConfig(_))
        ));
        assert_eq!(std::fs::read_dir(tmp.path()).unwrap().count(), 0);
    }

    #[test]
    fn clean_staging_removes_only_staging_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path()).unwrap();
        lib.stage_vm(&bios_vm("Left"), LIMITS).unwrap();
        std::fs::create_dir(tmp.path().join("Keep.jellybean")).unwrap();
        std::fs::write(tmp.path().join(".creating-file"), "not a folder").unwrap();
        assert_eq!(lib.clean_staging(), 1);
        let mut left: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, [".creating-file", "Keep.jellybean"]);
    }

    #[test]
    fn new_disk_and_efi_vars() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(tools) = real_tools(tmp.path()) else {
            return;
        };
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        let mut vm = preset(Arch::Aarch64, OsKind::Linux);
        vm.name = "Arm".into();
        let e = create(&lib, &vm, &DiskSource::New { size_gib: 1 }, &tools).unwrap();
        let info = tools
            .qemu_img
            .as_ref()
            .unwrap()
            .info(&e.path.join("disks/disk0.qcow2"))
            .unwrap();
        assert_eq!(info.virtual_size, 1 << 30);
        assert!(e.path.join("efi/vars.qcow2").is_file());
    }

    #[test]
    fn import_copies_the_image_into_the_first_new_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(tools) = real_tools(tmp.path()) else {
            return;
        };
        let img = tools.qemu_img.as_ref().unwrap();
        let src = tmp.path().join("old.qcow2");
        img.create_qcow2(&src, 2).unwrap();
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        let mut vm = bios_vm("Imported");
        vm.drives
            .push(Drive::new_disk("disk1", DriveInterface::Virtio)); // dropped
        let e = create(&lib, &vm, &DiskSource::Import { path: src.clone() }, &tools).unwrap();
        let cfg = e.config.unwrap();
        let disks: Vec<_> = cfg
            .drives
            .iter()
            .filter(|d| d.kind == DriveKind::Disk)
            .map(|d| d.id.as_str())
            .collect();
        assert_eq!(disks, ["disk0"]);
        assert_eq!(
            img.info(&e.path.join("disks/disk0.qcow2"))
                .unwrap()
                .virtual_size,
            2 << 30
        );
        assert!(src.is_file(), "the original stays");
    }
}
