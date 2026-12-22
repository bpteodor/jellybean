//! Host CPU, memory and free disk space.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;

const MIB: u64 = 1024 * 1024;

/// What the host can give to VMs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct HostResources {
    /// Logical CPUs (what `-smp` can use).
    pub cpu_count: u32,
    /// Physical cores, when the OS reports them.
    pub physical_cores: Option<u32>,
    /// Total RAM in MiB.
    pub memory_mib: u32,
    /// The VM library directory the disk figure refers to.
    pub library_dir: PathBuf,
    /// Free space on the library's volume in MiB, if it could be determined.
    pub disk_free_mib: Option<u32>,
}

/// Reads CPU count, RAM and free space of the volume holding `library_dir`
/// (which need not exist yet: its nearest existing ancestor is used).
pub fn host_resources(library_dir: &Path) -> HostResources {
    let cpu_count = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1);
    let physical_cores = sysinfo::System::physical_core_count()
        .ok()
        .map(|n| n as u32);
    let memory_mib = sysinfo::System::new()
        .map(|mut s| {
            s.refresh_memory();
            to_mib(s.total_memory())
        })
        .unwrap_or(0);
    HostResources {
        cpu_count,
        physical_cores,
        memory_mib,
        library_dir: library_dir.to_path_buf(),
        disk_free_mib: free_space_mib(library_dir),
    }
}

fn to_mib(bytes: u64) -> u32 {
    u32::try_from(bytes / MIB).unwrap_or(u32::MAX)
}

fn free_space_mib(path: &Path) -> Option<u32> {
    let existing = nearest_existing(path)?;
    let disks = sysinfo::Disks::new_with_refreshed_list().ok()?;
    let mounts: Vec<(PathBuf, u64)> = disks
        .iter()
        .map(|d| (d.mount_point().to_path_buf(), d.available_space()))
        .collect();
    best_mount(&existing, &mounts).map(to_mib)
}

fn nearest_existing(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .find(|p| p.exists())
        .and_then(|p| std::fs::canonicalize(p).ok())
}

/// Free bytes of the mount point that is the longest prefix of `path`.
fn best_mount(path: &Path, mounts: &[(PathBuf, u64)]) -> Option<u64> {
    mounts
        .iter()
        .filter(|(mp, _)| path.starts_with(mp))
        .max_by_key(|(mp, _)| mp.components().count())
        .map(|(_, free)| *free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_longest_matching_mount() {
        let mounts = vec![
            (PathBuf::from("/"), 100),
            (PathBuf::from("/Volumes/Data"), 5),
            (PathBuf::from("/Volumes/Other"), 7),
        ];
        assert_eq!(best_mount(Path::new("/Volumes/Data/VMs"), &mounts), Some(5));
        assert_eq!(best_mount(Path::new("/Users/me"), &mounts), Some(100));
        assert_eq!(best_mount(Path::new("/Users/me"), &[]), None);
    }

    #[test]
    fn reads_real_host_values() {
        let tmp = tempfile::tempdir().unwrap();
        let r = host_resources(&tmp.path().join("not/created/yet"));
        assert!(r.cpu_count >= 1);
        assert!(r.memory_mib > 256, "memory {}", r.memory_mib);
        assert!(
            r.disk_free_mib.is_some_and(|f| f > 0),
            "{:?}",
            r.disk_free_mib
        );
    }
}
