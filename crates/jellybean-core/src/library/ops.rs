//! Create, read, update, rename and delete VMs by id.

use serde::{Deserialize, Serialize};
use specta::Type;
use uuid::Uuid;

use super::create::{discard_staged, fill_staged, DiskSource};
use super::{Bundle, Library, VmEntry};
use crate::config::{validate_with, DriveInterface, DriveKind, Severity, VmConfig};
use crate::disk::QemuImg;
use crate::host::FirmwareInfo;
use crate::{Error, Result};

/// A new disk to create with a VM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct NewDiskSpec {
    pub size_gib: u32,
}

/// A drive's image as found on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct DriveStatus {
    pub drive_id: String,
    pub kind: DriveKind,
    /// Absolute path of the image; `None` for an empty CD-ROM.
    pub path: Option<std::path::PathBuf>,
    /// From `qemu-img info`, when the file exists and `qemu-img` is available.
    pub info: Option<crate::disk::DiskInfo>,
    pub error: Option<String>,
}

/// The QEMU pieces creating a VM may need.
#[derive(Debug, Clone)]
pub struct Tools {
    pub qemu_img: Option<QemuImg>,
    pub firmware: FirmwareInfo,
}

/// Host numbers validation checks against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostLimits {
    pub cpus: u32,
    pub memory_mib: u32,
}

impl Library {
    /// The bundle of the VM with `id`.
    pub fn find(&self, id: Uuid) -> Result<Bundle> {
        self.list()?
            .into_iter()
            .find(|e| e.config.as_ref().is_some_and(|c| c.id == id))
            .map(|e| Bundle {
                dir: e.path,
                config: e.config.expect("checked above"),
            })
            .ok_or_else(|| Error::NotFound(format!("No VM with id {id}.")))
    }

    /// The list entry of the VM with `id`.
    pub fn get(&self, id: Uuid) -> Result<VmEntry> {
        Ok(self.entry_of(self.find(id)?))
    }

    /// The list entry of `bundle`, marked when it lives outside the root.
    pub(super) fn entry_of(&self, bundle: Bundle) -> VmEntry {
        let external = self.is_external(&bundle.dir);
        VmEntry {
            external,
            ..entry(bundle)
        }
    }

    /// Whether `dir` is one of the bundles outside the root.
    pub fn is_external(&self, dir: &std::path::Path) -> bool {
        self.external.iter().any(|p| p == dir)
    }

    /// Creates a VM bundle from `config` in one go (see [`super::create`] for the phases).
    ///
    /// Disk drives that point into the bundle but have no file yet get a new qcow2 image
    /// of `new_disk.size_gib`; without `new_disk` such drives are dropped. UEFI VMs get
    /// their `efi/vars.qcow2`. On failure the half-made bundle is removed.
    pub fn create_vm(
        &self,
        config: &VmConfig,
        new_disk: Option<NewDiskSpec>,
        tools: &Tools,
        limits: HostLimits,
    ) -> Result<VmEntry> {
        let source = match new_disk {
            Some(spec) => DiskSource::New {
                size_gib: spec.size_gib,
            },
            None => DiskSource::None,
        };
        let mut staged = self.stage_vm(config, limits)?;
        let done = fill_staged(&mut staged, &source, tools, &mut |_| {})
            .and_then(|()| self.publish_staged(staged.clone()));
        if done.is_err() {
            discard_staged(&staged);
        }
        done
    }

    /// Adds a new empty disk of `size_gib` to VM `id`. The caller checks it is stopped.
    pub fn add_disk(
        &self,
        id: Uuid,
        interface: DriveInterface,
        size_gib: u32,
        img: Option<&QemuImg>,
    ) -> Result<VmEntry> {
        let img = img.ok_or_else(|| {
            Error::NotFound("qemu-img was not found: install QEMU to create disks.".into())
        })?;
        if size_gib == 0 {
            return Err(Error::InvalidConfig("Give the disk at least 1 GB.".into()));
        }
        let mut bundle = self.find(id)?;
        bundle.add_new_disk(img, interface, size_gib)?;
        Ok(self.entry_of(bundle))
    }

    /// Removes drive `drive_id` from VM `id`; a disk image inside the bundle goes to the
    /// Trash through `trash` (an ISO elsewhere is left alone). The caller checks the VM is
    /// stopped.
    pub fn remove_drive(
        &self,
        id: Uuid,
        drive_id: &str,
        trash: impl FnOnce(&std::path::Path) -> Result<()>,
    ) -> Result<VmEntry> {
        let mut bundle = self.find(id)?;
        if let Some(image) = bundle.remove_drive(drive_id)? {
            trash(&image)?;
        }
        Ok(self.entry_of(bundle))
    }

    /// Records the medium of removable drive `drive_id` (a CD-ROM): `Some(image)` puts an
    /// image in (an absolute path, kept absolute), `None` empties it. Allowed while the VM
    /// runs: the caller swaps the medium in QEMU first, so the config matches the guest.
    pub fn set_media(
        &self,
        id: Uuid,
        drive_id: &str,
        image: Option<&std::path::Path>,
    ) -> Result<VmEntry> {
        let mut bundle = self.find(id)?;
        let drive = removable_drive(&bundle, drive_id)?;
        if let Some(p) = image {
            if !p.is_absolute() {
                return Err(Error::InvalidConfig("The image needs a full path.".into()));
            }
            if !p.is_file() {
                return Err(Error::NotFound(format!("{} was not found.", p.display())));
            }
        }
        let new = image.map(std::path::Path::to_path_buf);
        let i = bundle
            .config
            .drives
            .iter()
            .position(|d| d.id == drive.id)
            .expect("found above");
        if bundle.config.drives[i].path != new {
            bundle.config.drives[i].path = new;
            bundle.save()?;
        }
        Ok(self.entry_of(bundle))
    }

    /// Grows disk `drive_id` of VM `id` to `size_gib`. The caller checks it is stopped.
    pub fn resize_disk(
        &self,
        id: Uuid,
        drive_id: &str,
        size_gib: u32,
        img: Option<&QemuImg>,
    ) -> Result<()> {
        let img = img.ok_or_else(|| {
            Error::NotFound("qemu-img was not found: install QEMU to resize disks.".into())
        })?;
        self.find(id)?.resize_disk(img, drive_id, size_gib)
    }

    /// Saves changed settings. The name is kept (use [`Library::rename_vm`]) and the
    /// architecture cannot change, because disks and firmware belong to it.
    pub fn update_vm(&self, config: &VmConfig, limits: HostLimits) -> Result<VmEntry> {
        let mut bundle = self.find(config.id)?;
        if config.arch != bundle.config.arch {
            return Err(Error::InvalidConfig(
                "The architecture of an existing VM cannot be changed.".into(),
            ));
        }
        let mut updated = config.clone();
        updated.name = bundle.config.name.clone();
        updated.schema_version = bundle.config.schema_version;
        check(&updated, limits)?;
        bundle.config = updated;
        bundle.save()?;
        Ok(self.entry_of(bundle))
    }

    /// Replaces the VM's free-text notes. Notes don't affect QEMU, so this is allowed while
    /// the VM runs (unlike [`Library::update_vm`]).
    pub fn set_notes(&self, id: Uuid, notes: &str) -> Result<VmEntry> {
        const MAX_NOTES: usize = 64 * 1024;
        if notes.len() > MAX_NOTES {
            return Err(Error::InvalidConfig(format!(
                "Notes are limited to {} KB.",
                MAX_NOTES / 1024
            )));
        }
        let mut bundle = self.find(id)?;
        if bundle.config.notes != notes {
            bundle.config.notes = notes.to_owned();
            bundle.save()?;
        }
        Ok(self.entry_of(bundle))
    }

    /// Renames the VM and its bundle folder.
    pub fn rename_vm(&self, id: Uuid, name: &str) -> Result<VmEntry> {
        if name.trim().is_empty() {
            return Err(Error::InvalidConfig("The name must not be empty.".into()));
        }
        let mut bundle = self.find(id)?;
        bundle.rename(name)?;
        Ok(self.entry_of(bundle))
    }

    /// Format and size of each drive's image.
    pub fn drive_status(&self, id: Uuid, img: Option<&QemuImg>) -> Result<Vec<DriveStatus>> {
        let bundle = self.find(id)?;
        Ok(bundle
            .config
            .drives
            .iter()
            .map(|d| {
                let path = d.resolve(&bundle.dir);
                let (info, error) = match (&path, img) {
                    (None, _) => (None, None),
                    (Some(p), _) if !p.exists() => {
                        (None, Some("The image file is missing.".into()))
                    }
                    (Some(_), None) => (None, Some("qemu-img was not found.".into())),
                    (Some(p), Some(img)) => match img.info(p) {
                        Ok(i) => (Some(i), None),
                        Err(e) => (None, Some(e.to_string())),
                    },
                };
                DriveStatus {
                    drive_id: d.id.clone(),
                    kind: d.kind,
                    path,
                    info,
                    error,
                }
            })
            .collect())
    }

    /// Moves the VM's bundle to the Trash. A VM outside the library is refused: the
    /// caller forgets its reference instead.
    pub fn delete_vm(&self, id: Uuid) -> Result<()> {
        let bundle = self.find(id)?;
        if self.is_external(&bundle.dir) {
            return Err(Error::InvalidConfig(format!(
                "\"{}\" lives outside the library. Remove it from Jellybean instead; its \
                 folder stays where it is.",
                bundle.config.name
            )));
        }
        bundle.delete_to_trash()
    }
}

/// The drive `drive_id` of `bundle`, when its media can be changed (CD-ROMs).
pub fn removable_drive(bundle: &Bundle, drive_id: &str) -> Result<crate::config::Drive> {
    let drive = bundle
        .config
        .drives
        .iter()
        .find(|d| d.id == drive_id)
        .ok_or_else(|| Error::NotFound(format!("This VM has no drive \"{drive_id}\".")))?;
    if drive.kind != DriveKind::Cdrom {
        return Err(Error::InvalidConfig(format!(
            "Drive \"{drive_id}\" is a disk: only CD/DVD drives take discs."
        )));
    }
    Ok(drive.clone())
}

/// Turns validation errors into one [`Error::InvalidConfig`].
pub(super) fn check(config: &VmConfig, limits: HostLimits) -> Result<()> {
    let errors: Vec<String> = validate_with(config, limits.cpus, limits.memory_mib)
        .into_iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| i.message)
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(Error::InvalidConfig(errors.join(" ")))
    }
}

pub(super) fn entry(bundle: Bundle) -> VmEntry {
    let folder_name = bundle
        .dir
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let last_used = crate::runner::logs::last_started(&bundle.dir.join("logs"));
    VmEntry {
        path: bundle.dir,
        folder_name,
        config: Some(bundle.config),
        error: None,
        last_used,
        external: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{preset, Firmware, OsKind};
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
        let mut vm = VmConfig::new(name, Arch::X86_64, OsKind::Linux);
        vm.system.firmware = Firmware::Bios;
        vm
    }

    fn lib(tmp: &std::path::Path) -> Library {
        Library::open(tmp.join("VMs")).unwrap()
    }

    #[test]
    fn remove_drive_trashes_only_images_inside_the_bundle() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = lib(tmp.path());
        let mut vm = bios_vm("Drives");
        let mut cd = crate::config::Drive::new_cdrom("cd0", DriveInterface::Sata);
        cd.path = Some(tmp.path().join("installer.iso"));
        vm.drives = vec![
            crate::config::Drive::new_disk("disk0", DriveInterface::Virtio),
            crate::config::Drive::new_disk("disk1", DriveInterface::Virtio),
            cd,
        ];
        std::fs::write(tmp.path().join("installer.iso"), "iso").unwrap();
        // No qemu-img needed: the bundle is made directly, the images written by hand.
        vm.id = Uuid::new_v4();
        let bundle = Bundle::create(&lib.root, &vm).unwrap();
        for d in ["disk0", "disk1"] {
            std::fs::write(bundle.dir.join(format!("disks/{d}.qcow2")), "img").unwrap();
        }
        let id = bundle.config.id;

        let mut trashed = Vec::new();
        let e = lib
            .remove_drive(id, "disk1", |p| {
                trashed.push(p.to_path_buf());
                Ok(())
            })
            .unwrap();
        let ids: Vec<_> = e.config.unwrap().drives.into_iter().map(|d| d.id).collect();
        assert_eq!(ids, ["disk0", "cd0"]);
        assert_eq!(trashed, [bundle.dir.join("disks/disk1.qcow2")]);

        lib.remove_drive(id, "cd0", |_| panic!("ISOs are never trashed"))
            .unwrap();
        assert!(tmp.path().join("installer.iso").exists());
        assert!(matches!(
            lib.remove_drive(id, "nope", |_| Ok(())),
            Err(Error::NotFound(_))
        ));
    }

    #[test]
    fn set_media_changes_only_cd_drives() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = lib(tmp.path());
        let mut vm = bios_vm("Media");
        vm.drives = vec![
            crate::config::Drive::new_disk("disk0", DriveInterface::Virtio),
            crate::config::Drive::new_cdrom("cd0", DriveInterface::Sata),
        ];
        vm.id = Uuid::new_v4();
        let id = Bundle::create(&lib.root, &vm).unwrap().config.id;
        let iso = tmp.path().join("my disc.iso");
        std::fs::write(&iso, "iso").unwrap();

        let e = lib.set_media(id, "cd0", Some(&iso)).unwrap();
        assert_eq!(e.config.unwrap().drives[1].path.as_deref(), Some(&*iso));
        // Saved to vm.toml.
        let cd = &lib.find(id).unwrap().config.drives[1];
        assert_eq!(cd.path.as_deref(), Some(&*iso));
        let e = lib.set_media(id, "cd0", None).unwrap();
        assert_eq!(e.config.unwrap().drives[1].path, None);

        assert!(matches!(
            lib.set_media(id, "disk0", Some(&iso)),
            Err(Error::InvalidConfig(_))
        ));
        assert!(matches!(
            lib.set_media(id, "cd9", None),
            Err(Error::NotFound(_))
        ));
        assert!(matches!(
            lib.set_media(id, "cd0", Some(std::path::Path::new("rel.iso"))),
            Err(Error::InvalidConfig(_))
        ));
        assert!(matches!(
            lib.set_media(id, "cd0", Some(&tmp.path().join("gone.iso"))),
            Err(Error::NotFound(_))
        ));
        assert_eq!(lib.find(id).unwrap().config.drives[1].path, None);
    }

    #[test]
    fn add_and_resize_disks() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(tools) = real_tools(tmp.path()) else {
            return;
        };
        let lib = lib(tmp.path());
        let id = lib
            .create_vm(&bios_vm("Grow"), None, &tools, LIMITS)
            .unwrap()
            .config
            .unwrap()
            .id;
        let img = tools.qemu_img.as_ref();
        assert!(matches!(
            lib.add_disk(id, DriveInterface::Virtio, 0, img),
            Err(Error::InvalidConfig(_))
        ));
        let e = lib.add_disk(id, DriveInterface::Nvme, 1, img).unwrap();
        let disk = e.config.unwrap().drives.pop().unwrap();
        assert_eq!(
            (disk.id.as_str(), disk.interface),
            ("disk0", DriveInterface::Nvme)
        );
        let path = e.path.join("disks/disk0.qcow2");
        assert!(!e.path.join("disks/disk0.qcow2.part").exists());

        lib.resize_disk(id, "disk0", 3, img).unwrap();
        assert_eq!(img.unwrap().info(&path).unwrap().virtual_size, 3 << 30);
        assert!(matches!(
            lib.resize_disk(id, "disk0", 2, img),
            Err(Error::InvalidConfig(_))
        ));
        assert!(matches!(
            lib.add_disk(id, DriveInterface::Virtio, 1, None),
            Err(Error::NotFound(_))
        ));
    }

    #[test]
    fn set_notes_saves_only_the_notes() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = lib(tmp.path());
        let cfg = lib
            .create_vm(&bios_vm("Notes"), None, &no_tools(), LIMITS)
            .unwrap()
            .config
            .unwrap();
        let e = lib
            .set_notes(cfg.id, "root password: hunter2\nline two")
            .unwrap();
        let saved = lib.get(cfg.id).unwrap().config.unwrap();
        assert_eq!(saved.notes, "root password: hunter2\nline two");
        assert_eq!(e.config.unwrap(), saved);
        let mut rest = saved.clone();
        rest.notes = cfg.notes.clone();
        assert_eq!(rest, cfg, "nothing else changed");

        let big = "x".repeat(64 * 1024 + 1);
        assert!(matches!(
            lib.set_notes(cfg.id, &big),
            Err(Error::InvalidConfig(_))
        ));
        assert!(matches!(
            lib.set_notes(Uuid::new_v4(), "x"),
            Err(Error::NotFound(_))
        ));
    }

    #[test]
    fn create_without_disk_drops_dangling_drives() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = lib(tmp.path());
        let mut vm = preset(Arch::X86_64, OsKind::Linux);
        vm.system.firmware = Firmware::Bios;
        let e = lib.create_vm(&vm, None, &no_tools(), LIMITS).unwrap();
        let cfg = e.config.unwrap();
        assert_ne!(cfg.id, vm.id, "a fresh id is assigned");
        assert_eq!(cfg.drives.len(), 1, "only the CD-ROM is left");
        assert_eq!(lib.get(cfg.id).unwrap().config.unwrap(), cfg);
    }

    #[test]
    fn create_rejects_invalid_config_and_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = lib(tmp.path());
        let mut vm = bios_vm("Big");
        vm.system.cores = 64;
        let e = lib.create_vm(&vm, None, &no_tools(), LIMITS).unwrap_err();
        assert!(matches!(e, Error::InvalidConfig(_)), "{e:?}");
        assert!(lib.list().unwrap().is_empty());
    }

    #[test]
    fn create_uefi_without_qemu_img_fails_cleanly() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = lib(tmp.path());
        let vm = VmConfig::new("U", Arch::Aarch64, OsKind::Linux);
        let e = lib.create_vm(&vm, None, &no_tools(), LIMITS).unwrap_err();
        assert!(matches!(e, Error::NotFound(_)), "{e:?}");
        assert!(lib.list().unwrap().is_empty(), "bundle removed");
    }

    #[test]
    fn create_with_disk_and_efi_vars() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(tools) = real_tools(tmp.path()) else {
            return;
        };
        let lib = lib(tmp.path());
        let vm = preset(Arch::Aarch64, OsKind::Linux);
        let e = lib
            .create_vm(&vm, Some(NewDiskSpec { size_gib: 1 }), &tools, LIMITS)
            .unwrap();
        assert!(e.path.join("disks/disk0.qcow2").is_file());
        assert!(e.path.join("efi/vars.qcow2").is_file());
        assert_eq!(e.config.unwrap().drives.len(), 2);
    }

    #[test]
    fn drive_status_reports_sizes_and_missing_files() {
        let tmp = tempfile::tempdir().unwrap();
        let Some(tools) = real_tools(tmp.path()) else {
            return;
        };
        let lib = lib(tmp.path());
        let mut vm = preset(Arch::Aarch64, OsKind::Linux);
        vm.drives.push(crate::config::Drive::new_disk(
            "disk9",
            crate::config::DriveInterface::Virtio,
        ));
        let id = lib
            .create_vm(&vm, Some(NewDiskSpec { size_gib: 2 }), &tools, LIMITS)
            .unwrap()
            .config
            .unwrap()
            .id;
        std::fs::remove_file(lib.get(id).unwrap().path.join("disks/disk9.qcow2")).unwrap();
        let st = lib.drive_status(id, tools.qemu_img.as_ref()).unwrap();
        let ids: Vec<_> = st.iter().map(|s| s.drive_id.as_str()).collect();
        assert_eq!(ids, ["disk0", "cd0", "disk9"]);
        assert_eq!(st[0].info.as_ref().unwrap().virtual_size, 2 << 30);
        assert_eq!((st[1].path.as_ref(), st[1].error.as_ref()), (None, None));
        assert!(st[2].error.as_ref().unwrap().contains("missing"));
        let no_img = lib.drive_status(id, None).unwrap();
        assert!(no_img[0].error.as_ref().unwrap().contains("qemu-img"));
    }

    #[test]
    fn update_keeps_name_and_arch() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = lib(tmp.path());
        let created = lib
            .create_vm(&bios_vm("Keep"), None, &no_tools(), LIMITS)
            .unwrap();
        let mut cfg = created.config.unwrap();
        cfg.system.cores = 4;
        cfg.system.memory_mib = 4096;
        cfg.name = "Sneaky".into();
        let updated = lib.update_vm(&cfg, LIMITS).unwrap().config.unwrap();
        assert_eq!((updated.system.cores, updated.system.memory_mib), (4, 4096));
        assert_eq!(updated.name, "Keep");

        cfg.arch = Arch::Aarch64;
        assert!(lib.update_vm(&cfg, LIMITS).is_err());
        cfg.arch = Arch::X86_64;
        cfg.system.memory_mib = 1 << 20;
        assert!(lib.update_vm(&cfg, LIMITS).is_err());
        assert_eq!(
            lib.get(cfg.id).unwrap().config.unwrap().system.memory_mib,
            4096
        );
    }

    #[test]
    fn rename_and_unknown_ids() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = lib(tmp.path());
        let id = lib
            .create_vm(&bios_vm("A"), None, &no_tools(), LIMITS)
            .unwrap()
            .config
            .unwrap()
            .id;
        let e = lib.rename_vm(id, "B").unwrap();
        assert_eq!(e.folder_name, "B");
        assert_eq!(e.config.unwrap().name, "B");
        assert!(lib.rename_vm(id, " ").is_err());
        let unknown = Uuid::new_v4();
        assert!(matches!(lib.get(unknown), Err(Error::NotFound(_))));
        assert!(matches!(lib.delete_vm(unknown), Err(Error::NotFound(_))));
    }
}
