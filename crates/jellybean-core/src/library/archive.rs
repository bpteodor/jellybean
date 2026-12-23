//! Exporting a VM as one `.jellybean.tar.zst` file, and importing it again.
//!
//! The archive is a zstd-compressed tar of the bundle under its folder name
//! (`<Name>.jellybean/…`), without `run/` (sockets and pid files) and `logs/`. A linked
//! clone's disks read from another VM, so they are exported flattened: a standalone copy
//! with the base disk's data merged in.

use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use super::Bundle;
use crate::disk::QemuImg;
use crate::{Error, Result};

/// File name ending of an exported VM.
pub const ARCHIVE_EXT: &str = "jellybean.tar.zst";
/// Folders of a bundle that are not exported.
const SKIPPED: [&str; 2] = ["run", "logs"];
/// zstd level: fast, and still shrinks empty disk space to nothing.
const ZSTD_LEVEL: i32 = 3;

/// Writes `bundle` to `dest` as a compressed archive. `on_progress` gets 0–100 (by
/// bytes read). The VM must be stopped. With `img`, linked-clone disks are flattened;
/// without it they are exported as they are and need their base VM to be useful.
pub fn export_vm(
    bundle: &Bundle,
    dest: &Path,
    img: Option<&QemuImg>,
    on_progress: &mut dyn FnMut(f64),
) -> Result<()> {
    let top = bundle
        .dir
        .file_name()
        .ok_or_else(|| Error::NotFound("The VM folder has no name.".into()))?
        .to_owned();
    let files = exported_files(&bundle.dir)?;
    // Linked-clone disks: flatten each into a temporary file next to the archive.
    let part = with_suffix(dest, ".part");
    let mut flattened: Vec<(PathBuf, PathBuf)> = Vec::new();
    let cleanup = |flattened: &[(PathBuf, PathBuf)]| {
        for (_, tmp) in flattened {
            let _ = std::fs::remove_file(tmp);
        }
    };
    if let Some(img) = img {
        for (i, rel) in files.iter().enumerate() {
            if !rel.starts_with("disks") {
                continue;
            }
            let path = bundle.dir.join(rel);
            let linked = img
                .info(&path)
                .map(|info| info.backing_file.is_some())
                .unwrap_or(false);
            if linked {
                let tmp = with_suffix(dest, &format!(".flat{i}.qcow2"));
                let _ = std::fs::remove_file(&tmp);
                if let Err(e) = img.convert_to_qcow2(&path, &tmp, |_| {}) {
                    cleanup(&flattened);
                    return Err(e);
                }
                flattened.push((rel.clone(), tmp));
            }
        }
    }
    let source_of = |rel: &Path| -> PathBuf {
        flattened
            .iter()
            .find(|(r, _)| r == rel)
            .map_or_else(|| bundle.dir.join(rel), |(_, tmp)| tmp.clone())
    };
    let total: u64 = files
        .iter()
        .map(|rel| std::fs::metadata(source_of(rel)).map_or(0, |m| m.len()))
        .sum();

    let written = (|| -> Result<()> {
        let out = BufWriter::new(File::create(&part)?);
        let mut zst = zstd::Encoder::new(out, ZSTD_LEVEL)?;
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()) as u32;
        let _ = zst.multithread(threads.min(8));
        let mut tar = tar::Builder::new(zst);
        tar.mode(tar::HeaderMode::Deterministic);
        let mut done = 0u64;
        on_progress(0.0);
        for dir in exported_dirs(&bundle.dir)? {
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Directory);
            header.set_mode(0o755);
            header.set_size(0);
            tar.append_data(&mut header, Path::new(&top).join(&dir), io::empty())?;
        }
        for rel in &files {
            let src = source_of(rel);
            let file = File::open(&src)?;
            let meta = file.metadata()?;
            let mut header = tar::Header::new_gnu();
            header.set_metadata_in_mode(&meta, tar::HeaderMode::Deterministic);
            header.set_size(meta.len());
            let base = done;
            let mut reader = Counting {
                inner: file,
                read: 0,
                on_read: &mut |n| {
                    on_progress(((base + n) as f64 / total.max(1) as f64 * 99.0).min(99.0))
                },
            };
            tar.append_data(&mut header, Path::new(&top).join(rel), &mut reader)?;
            done += meta.len();
        }
        let zst = tar.into_inner()?;
        let mut out = zst.finish()?;
        out.flush()?;
        out.get_ref().sync_all()?;
        Ok(())
    })();
    cleanup(&flattened);
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    std::fs::rename(&part, dest)?;
    on_progress(100.0);
    Ok(())
}

/// The default file name for exporting `bundle`.
pub fn archive_name(bundle: &Bundle) -> String {
    let stem = bundle
        .dir
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| bundle.config.name.clone());
    format!("{stem}.{ARCHIVE_EXT}")
}

/// Regular files of the bundle to export, relative to it, sorted.
fn exported_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    walk(dir, Path::new(""), &mut |rel, is_dir| {
        if !is_dir {
            out.push(rel.to_path_buf());
        }
    })?;
    out.sort();
    Ok(out)
}

/// Folders of the bundle to export (so empty ones survive), sorted.
fn exported_dirs(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = vec![PathBuf::new()];
    walk(dir, Path::new(""), &mut |rel, is_dir| {
        if is_dir {
            out.push(rel.to_path_buf());
        }
    })?;
    out.sort();
    Ok(out)
}

fn walk(root: &Path, rel: &Path, f: &mut dyn FnMut(&Path, bool)) -> Result<()> {
    for item in std::fs::read_dir(root.join(rel))? {
        let item = item?;
        let name = item.file_name();
        let path = rel.join(&name);
        if rel.as_os_str().is_empty() && SKIPPED.iter().any(|s| name == *s) {
            continue;
        }
        let kind = item.file_type()?;
        if kind.is_dir() {
            f(&path, true);
            walk(root, &path, f)?;
        } else if kind.is_file() {
            f(&path, false);
        }
    }
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// A reader that reports how many bytes went through it.
struct Counting<'a, R> {
    inner: R,
    read: u64,
    on_read: &'a mut dyn FnMut(u64),
}

impl<R: Read> Read for Counting<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read += n as u64;
        // Every 8 MiB is plenty for a progress bar.
        if n > 0 && (self.read >> 23) != ((self.read - n as u64) >> 23) {
            (self.on_read)(self.read);
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OsKind;
    use crate::library::Library;
    use crate::{Arch, VmConfig};

    /// The entries of an archive: path → (is a folder, contents).
    pub(crate) fn read_archive(path: &Path) -> Vec<(String, bool, Vec<u8>)> {
        let mut out = Vec::new();
        let dec = zstd::Decoder::new(File::open(path).unwrap()).unwrap();
        let mut ar = tar::Archive::new(dec);
        for e in ar.entries().unwrap() {
            let mut e = e.unwrap();
            let name = e.path().unwrap().to_string_lossy().into_owned();
            let dir = e.header().entry_type().is_dir();
            let mut data = Vec::new();
            e.read_to_end(&mut data).unwrap();
            out.push((name, dir, data));
        }
        out
    }

    pub(crate) fn sample(lib: &Library) -> Bundle {
        let b = Bundle::create(
            lib.root(),
            &VmConfig::new("Test VM", Arch::Aarch64, OsKind::Linux),
        )
        .unwrap();
        std::fs::write(b.dir.join("disks/disk0.qcow2"), vec![3u8; 20 << 20]).unwrap();
        std::fs::write(b.dir.join("efi-vars.fd"), "vars").unwrap();
        std::fs::create_dir_all(b.dir.join("run")).unwrap();
        std::fs::write(b.dir.join("run/qemu.pid"), "1").unwrap();
        std::fs::write(b.dir.join("logs/qemu-1.log"), "log").unwrap();
        b
    }

    #[test]
    fn exports_the_bundle_without_run_and_logs() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        let b = sample(&lib);
        assert_eq!(archive_name(&b), "Test VM.jellybean.tar.zst");
        let dest = tmp.path().join(archive_name(&b));
        let mut seen = Vec::new();
        export_vm(&b, &dest, None, &mut |p| seen.push(p)).unwrap();
        assert!(!with_suffix(&dest, ".part").exists());
        assert_eq!(seen.first(), Some(&0.0));
        assert_eq!(seen.last(), Some(&100.0));
        assert!(seen.len() > 2, "progress while reading the disk: {seen:?}");

        let entries = read_archive(&dest);
        let names: Vec<_> = entries.iter().map(|e| e.0.trim_end_matches('/')).collect();
        assert!(names.contains(&"Test VM.jellybean"));
        assert!(names.contains(&"Test VM.jellybean/vm.toml"));
        assert!(names.contains(&"Test VM.jellybean/disks/disk0.qcow2"));
        assert!(names.contains(&"Test VM.jellybean/efi"), "{names:?}");
        assert!(!names
            .iter()
            .any(|n| n.contains("/run") || n.contains("/logs")));
        let disk = entries
            .iter()
            .find(|e| e.0.ends_with("disk0.qcow2"))
            .unwrap();
        assert_eq!(disk.2, vec![3u8; 20 << 20]);
        // Compressed, not stored.
        assert!(std::fs::metadata(&dest).unwrap().len() < 1 << 20);
    }

    #[test]
    fn a_failed_export_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        let b = sample(&lib);
        let dest = tmp.path().join("missing-folder/out.jellybean.tar.zst");
        assert!(export_vm(&b, &dest, None, &mut |_| {}).is_err());
        assert!(!with_suffix(&dest, ".part").exists());
    }

    #[test]
    fn linked_clones_are_flattened() {
        let Some(img) = crate::disk::tests::real_qemu_img() else {
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        let base = Bundle::create(
            lib.root(),
            &VmConfig::new("Base", Arch::Aarch64, OsKind::Linux),
        )
        .unwrap();
        let clone = Bundle::create(
            lib.root(),
            &VmConfig::new("Clone", Arch::Aarch64, OsKind::Linux),
        )
        .unwrap();
        let base_disk = base.dir.join("disks/disk0.qcow2");
        img.create_qcow2(&base_disk, 1).unwrap();
        img.create_overlay(&clone.dir.join("disks/disk0.qcow2"), &base_disk)
            .unwrap();

        let dest = tmp.path().join("clone.jellybean.tar.zst");
        export_vm(&clone, &dest, Some(&img), &mut |_| {}).unwrap();
        let disk = read_archive(&dest)
            .into_iter()
            .find(|e| e.0.ends_with("disks/disk0.qcow2"))
            .unwrap();
        let out = tmp.path().join("check.qcow2");
        std::fs::write(&out, disk.2).unwrap();
        assert_eq!(img.info(&out).unwrap().backing_file, None);
        let leftovers: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".flat"))
            .collect();
        assert!(leftovers.is_empty());
    }
}
