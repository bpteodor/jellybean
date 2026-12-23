//! App-wide preferences, kept in `preferences.toml` in the app's data folder (see
//! [`crate::paths::preferences_file`]). Every field has a default, so a missing or
//! partly written file still loads.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::config::{max_memory_mib, OsKind, VmConfig, MIN_MEMORY_MIB};
use crate::library::HostLimits;
use crate::{Error, Result};

/// The app's colour scheme.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Follow macOS (light or dark).
    #[default]
    System,
    Light,
    Dark,
}

/// Everything the Preferences window sets.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct Preferences {
    /// A folder with `qemu-system-*` and `qemu-img`, searched before `PATH` and Homebrew.
    pub qemu_dir: Option<PathBuf>,
    /// Where the VMs live; `None` is the default library folder.
    pub library_dir: Option<PathBuf>,
    /// Cores for new VMs instead of the preset's.
    pub default_cores: Option<u32>,
    /// Memory for new VMs instead of the preset's, in MiB.
    pub default_memory_mib: Option<u32>,
    pub theme: Theme,
}

impl Preferences {
    /// Reads the preferences at `path`; a missing file gives the defaults.
    pub fn load(path: &Path) -> Result<Preferences> {
        match std::fs::read_to_string(path) {
            Ok(text) => toml::from_str(&text).map_err(|e| {
                Error::InvalidConfig(format!("{} can't be read: {}", path.display(), e.message()))
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Writes the preferences to `path` (through a temporary file, so a crash never
    /// leaves half a file).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(self)
            .map_err(|e| Error::InvalidConfig(format!("Preferences can't be saved: {e}")))?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Checks the values against this Mac. The library folder is checked when it is
    /// moved, not here.
    pub fn validate(&self, host: HostLimits) -> Result<()> {
        if let Some(dir) = &self.qemu_dir {
            if !dir.is_dir() {
                return Err(Error::InvalidConfig(format!(
                    "The QEMU folder {} doesn't exist.",
                    dir.display()
                )));
            }
        }
        if let Some(dir) = &self.library_dir {
            if !dir.is_absolute() {
                return Err(Error::InvalidConfig(
                    "The library folder must be a full path.".into(),
                ));
            }
        }
        if let Some(cores) = self.default_cores {
            if cores == 0 || cores > host.cpus {
                return Err(Error::InvalidConfig(format!(
                    "Default cores must be between 1 and {}.",
                    host.cpus
                )));
            }
        }
        if let Some(mem) = self.default_memory_mib {
            let max = max_memory_mib(host.memory_mib);
            if !(MIN_MEMORY_MIB..=max).contains(&mem) {
                return Err(Error::InvalidConfig(format!(
                    "Default memory must be between {MIN_MEMORY_MIB} MiB and {max} MiB."
                )));
            }
        }
        Ok(())
    }

    /// The library folder in use.
    pub fn library_dir(&self) -> Option<PathBuf> {
        self.library_dir
            .clone()
            .or_else(crate::paths::default_library_dir)
    }

    /// Puts the default cores and memory into a new VM's preset, but never below what
    /// its OS needs (Windows 11: 2 cores, 4 GiB).
    pub fn apply_defaults(&self, vm: &mut VmConfig) {
        let (min_cores, min_mem) = match vm.os {
            OsKind::Windows => (2, 4096),
            OsKind::Linux | OsKind::Other => (1, MIN_MEMORY_MIB),
        };
        if let Some(cores) = self.default_cores {
            vm.system.cores = cores.max(min_cores);
        }
        if let Some(mem) = self.default_memory_mib {
            vm.system.memory_mib = mem.max(min_mem);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::preset;
    use crate::Arch;

    const HOST: HostLimits = HostLimits {
        cpus: 8,
        memory_mib: 16384,
    };

    #[test]
    fn missing_file_gives_defaults_and_save_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("Jellybean/preferences.toml");
        assert_eq!(Preferences::load(&path).unwrap(), Preferences::default());
        let p = Preferences {
            qemu_dir: Some("/opt/qemu/bin".into()),
            library_dir: Some("/Volumes/Big/VMs".into()),
            default_cores: Some(4),
            default_memory_mib: Some(4096),
            theme: Theme::Dark,
        };
        p.save(&path).unwrap();
        assert_eq!(Preferences::load(&path).unwrap(), p);
        assert!(!path.with_extension("toml.tmp").exists());
    }

    #[test]
    fn partial_and_broken_files() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("preferences.toml");
        std::fs::write(&path, "theme = \"light\"\n").unwrap();
        let p = Preferences::load(&path).unwrap();
        assert_eq!(p.theme, Theme::Light);
        assert_eq!(p.default_cores, None);
        std::fs::write(&path, "theme = 3").unwrap();
        let e = Preferences::load(&path).unwrap_err();
        assert!(e.to_string().contains("can't be read"), "{e}");
    }

    #[test]
    fn validate_checks_ranges_and_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let ok = Preferences {
            qemu_dir: Some(tmp.path().into()),
            library_dir: Some(tmp.path().join("VMs")),
            default_cores: Some(8),
            default_memory_mib: Some(64),
            theme: Theme::System,
        };
        ok.validate(HOST).unwrap();
        let bad = [
            Preferences {
                qemu_dir: Some(tmp.path().join("missing")),
                ..ok.clone()
            },
            Preferences {
                library_dir: Some("relative/VMs".into()),
                ..ok.clone()
            },
            Preferences {
                default_cores: Some(0),
                ..ok.clone()
            },
            Preferences {
                default_cores: Some(9),
                ..ok.clone()
            },
            Preferences {
                default_memory_mib: Some(16384),
                ..ok.clone()
            },
        ];
        for p in bad {
            assert!(p.validate(HOST).is_err(), "{p:?}");
        }
    }

    #[test]
    fn defaults_replace_the_preset_but_respect_windows_minimums() {
        let p = Preferences {
            default_cores: Some(1),
            default_memory_mib: Some(1024),
            ..Preferences::default()
        };
        let mut linux = preset(Arch::Aarch64, OsKind::Linux);
        p.apply_defaults(&mut linux);
        assert_eq!((linux.system.cores, linux.system.memory_mib), (1, 1024));
        let mut windows = preset(Arch::Aarch64, OsKind::Windows);
        p.apply_defaults(&mut windows);
        assert_eq!((windows.system.cores, windows.system.memory_mib), (2, 4096));
        let mut untouched = preset(Arch::Aarch64, OsKind::Linux);
        Preferences::default().apply_defaults(&mut untouched);
        assert_eq!(
            untouched.system,
            preset(Arch::Aarch64, OsKind::Linux).system
        );
    }
}
