//! Moving the whole library to another folder (Preferences → Library → Move…).
//!
//! Bundles on the same volume are renamed, which is instant. Across volumes they are
//! copied first, and the originals deleted only once every copy is complete, so a
//! failure part-way leaves the library where it was. Linked clones store their base
//! disk's absolute path, so their images are pointed at the new location afterwards.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::BUNDLE_EXT;
use crate::disk::QemuImg;
use crate::{Error, Result};

/// `EXDEV`, "cross-device link", on macOS and Linux: rename can't move across volumes.
const EXDEV: i32 = 18;
/// Copies read this much at a time; all-zero chunks become holes.
const CHUNK: usize = 1 << 20;

/// What a move would do: the bundles found and how much data they hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovePlan {
    pub bundles: Vec<PathBuf>,
    pub bytes: u64,
}

/// Checks that the library at `from` can move to `to` and lists what would move.
pub fn plan_move(from: &Path, to: &Path) -> Result<MovePlan> {
    if !to.is_absolute() {
        return Err(Error::InvalidConfig(
            "The library folder must be a full path.".into(),
        ));
    }
    let from_c = std::fs::canonicalize(from)?;
    let to_c = canonical_or_self(to);
    if to_c == from_c {
        return Err(Error::InvalidConfig(
            "That is already the library folder.".into(),
        ));
    }
    if to_c.starts_with(&from_c) {
        return Err(Error::InvalidConfig(
            "The library can't move into a folder inside itself.".into(),
        ));
    }
    if to.exists() && !to.is_dir() {
        return Err(Error::InvalidConfig(format!(
            "{} is a file, not a folder.",
            to.display()
        )));
    }
    let bundles = bundles_in(from)?;
    for b in &bundles {
        let dest = to.join(b.file_name().expect("bundle has a name"));
        if dest.exists() {
            return Err(Error::InvalidConfig(format!(
                "{} already has a VM folder named {}.",
                to.display(),
                dest.file_name().unwrap_or_default().to_string_lossy()
            )));
        }
    }
    let bytes = bundles.iter().map(|b| dir_size(b)).sum();
    Ok(MovePlan { bundles, bytes })
}

/// Moves every bundle of the library at `from` into `to` (created if missing) and
/// re-points linked clones. `on_progress` gets 0–100. Returns how many VMs moved.
/// The VMs must be stopped.
pub fn move_library(
    from: &Path,
    to: &Path,
    img: Option<&QemuImg>,
    on_progress: &mut dyn FnMut(f64),
) -> Result<usize> {
    move_with(from, to, img, on_progress, &|a, b| std::fs::rename(a, b))
}

/// [`move_library`] with the rename to use (tests force the cross-volume copy).
fn move_with(
    from: &Path,
    to: &Path,
    img: Option<&QemuImg>,
    on_progress: &mut dyn FnMut(f64),
    rename: &dyn Fn(&Path, &Path) -> std::io::Result<()>,
) -> Result<usize> {
    let plan = plan_move(from, to)?;
    std::fs::create_dir_all(to)?;
    let from_c = std::fs::canonicalize(from)?;
    let to_c = std::fs::canonicalize(to)?;
    let total = plan.bytes.max(1) as f64;
    let mut done = 0u64;
    on_progress(0.0);

    enum Moved {
        Renamed(PathBuf, PathBuf),
        Copied(PathBuf, PathBuf),
    }
    let mut moved: Vec<Moved> = Vec::new();
    let mut step = || -> Result<()> {
        for src in &plan.bundles {
            let dest = to.join(src.file_name().expect("bundle has a name"));
            let size = dir_size(src);
            match rename(src, &dest) {
                Ok(()) => moved.push(Moved::Renamed(src.clone(), dest)),
                Err(e) if e.raw_os_error() == Some(EXDEV) => {
                    let base = done;
                    let r = copy_dir(src, &dest, &mut |n| {
                        on_progress(((base + n) as f64 / total * 95.0).min(95.0));
                    });
                    // Pushed before checking, so a half copy is cleaned up too.
                    moved.push(Moved::Copied(src.clone(), dest));
                    r?;
                }
                Err(e) => return Err(e.into()),
            }
            done += size;
            on_progress((done as f64 / total * 95.0).min(95.0));
        }
        Ok(())
    };
    if let Err(e) = step() {
        // Put back what moved; the library stays where it was.
        for m in moved.into_iter().rev() {
            match m {
                Moved::Renamed(src, dest) => {
                    let _ = std::fs::rename(dest, src);
                }
                Moved::Copied(_, dest) => {
                    let _ = std::fs::remove_dir_all(dest);
                }
            }
        }
        return Err(e);
    }
    for m in &moved {
        if let Moved::Copied(src, _) = m {
            std::fs::remove_dir_all(src)?;
        }
    }
    if let Some(img) = img {
        for b in bundles_in(&to_c)? {
            repoint_overlays(img, &b, &from_c, &to_c)?;
        }
    }
    on_progress(100.0);
    Ok(plan.bundles.len())
}

/// Re-points disks of `bundle` whose backing file was under `from` to the same place
/// under `to`.
fn repoint_overlays(img: &QemuImg, bundle: &Path, from: &Path, to: &Path) -> Result<()> {
    let Ok(disks) = std::fs::read_dir(bundle.join("disks")) else {
        return Ok(());
    };
    for disk in disks {
        let path = disk?.path();
        if !path.is_file() {
            continue;
        }
        let Ok(info) = img.info(&path) else { continue };
        let (Some(backing), Some(format)) = (info.backing_file, info.backing_format) else {
            continue;
        };
        if let Ok(rest) = Path::new(&backing).strip_prefix(from) {
            img.rebase_moved(&path, &to.join(rest), &format)?;
        }
    }
    Ok(())
}

/// The `*.jellybean` folders directly in `dir`, sorted.
fn bundles_in(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for item in std::fs::read_dir(dir)? {
        let path = item?.path();
        if path.is_dir() && path.extension().and_then(|e| e.to_str()) == Some(BUNDLE_EXT) {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

fn canonical_or_self(p: &Path) -> PathBuf {
    // The target may not exist yet: resolve its nearest existing parent.
    if let Ok(c) = std::fs::canonicalize(p) {
        return c;
    }
    match (p.parent(), p.file_name()) {
        (Some(parent), Some(name)) => canonical_or_self(parent).join(name),
        _ => p.to_path_buf(),
    }
}

/// Bytes in the regular files under `dir`.
fn dir_size(dir: &Path) -> u64 {
    let Ok(items) = std::fs::read_dir(dir) else {
        return 0;
    };
    items
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

/// Copies the regular files and folders under `src` to `dest` (which must not exist),
/// keeping holes in sparse files. Sockets and other special files (a stopped VM's
/// leftovers in `run/`) are skipped. `on_bytes` gets the bytes copied so far.
fn copy_dir(src: &Path, dest: &Path, on_bytes: &mut dyn FnMut(u64)) -> Result<()> {
    let mut copied = 0u64;
    copy_dir_inner(src, dest, &mut copied, on_bytes)
}

fn copy_dir_inner(
    src: &Path,
    dest: &Path,
    copied: &mut u64,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<()> {
    std::fs::create_dir(dest)?;
    for item in std::fs::read_dir(src)? {
        let item = item?;
        let kind = item.file_type()?;
        let to = dest.join(item.file_name());
        if kind.is_dir() {
            copy_dir_inner(&item.path(), &to, copied, on_bytes)?;
        } else if kind.is_file() {
            copy_file(&item.path(), &to, copied, on_bytes)?;
        }
    }
    Ok(())
}

fn copy_file(
    src: &Path,
    dest: &Path,
    copied: &mut u64,
    on_bytes: &mut dyn FnMut(u64),
) -> Result<()> {
    let mut input = std::fs::File::open(src)?;
    let meta = input.metadata()?;
    let mut output = std::fs::File::create(dest)?;
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = read_full(&mut input, &mut buf)?;
        if n == 0 {
            break;
        }
        if buf[..n].iter().all(|&b| b == 0) {
            output.seek(SeekFrom::Current(n as i64))?;
        } else {
            output.write_all(&buf[..n])?;
        }
        *copied += n as u64;
        on_bytes(*copied);
    }
    // A file ending in a hole needs its length set explicitly.
    output.set_len(meta.len())?;
    output.set_permissions(meta.permissions())?;
    output.sync_all()?;
    Ok(())
}

/// Reads until `buf` is full or the file ends.
fn read_full(f: &mut std::fs::File, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match f.read(&mut buf[n..])? {
            0 => break,
            k => n += k,
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::OsKind;
    use crate::library::{Bundle, Library};
    use crate::{Arch, VmConfig};

    fn library_with(names: &[&str]) -> (tempfile::TempDir, Library) {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::open(tmp.path().join("VMs")).unwrap();
        for name in names {
            let b = Bundle::create(
                lib.root(),
                &VmConfig::new(*name, Arch::Aarch64, OsKind::Linux),
            )
            .unwrap();
            std::fs::write(b.dir.join("disks/disk0.img"), vec![7u8; 3 * CHUNK + 5]).unwrap();
        }
        (tmp, lib)
    }

    #[test]
    fn plan_refuses_bad_targets() {
        let (tmp, lib) = library_with(&["A"]);
        let root = lib.root();
        for to in [root.to_path_buf(), root.join("inner"), PathBuf::from("rel")] {
            assert!(plan_move(root, &to).is_err(), "{}", to.display());
        }
        let busy = tmp.path().join("Other");
        std::fs::create_dir_all(busy.join("A.jellybean")).unwrap();
        let e = plan_move(root, &busy).unwrap_err();
        assert!(e.to_string().contains("already has a VM folder"), "{e}");
        let file = tmp.path().join("file");
        std::fs::write(&file, "").unwrap();
        assert!(plan_move(root, &file).is_err());

        let plan = plan_move(root, &tmp.path().join("New/VMs")).unwrap();
        assert_eq!(plan.bundles.len(), 1);
        assert!(plan.bytes >= (3 * CHUNK + 5) as u64);
    }

    #[test]
    fn moves_every_bundle_and_reports_progress() {
        let (tmp, lib) = library_with(&["A", "B"]);
        std::fs::write(lib.root().join("notes.txt"), "stays").unwrap();
        let to = tmp.path().join("Elsewhere/VMs");
        let mut seen = Vec::new();
        let n = move_library(lib.root(), &to, None, &mut |p| seen.push(p)).unwrap();
        assert_eq!(n, 2);
        let moved = Library::open(&to).unwrap().list().unwrap();
        assert_eq!(moved.len(), 2);
        assert!(moved.iter().all(|e| e.config.is_some()));
        assert!(lib.list().unwrap().is_empty());
        assert!(lib.root().join("notes.txt").exists(), "only bundles move");
        assert_eq!(seen.first(), Some(&0.0));
        assert_eq!(seen.last(), Some(&100.0));
    }

    fn cross_volume(_: &Path, _: &Path) -> std::io::Result<()> {
        Err(std::io::Error::from_raw_os_error(EXDEV))
    }

    #[test]
    fn across_volumes_bundles_are_copied_then_removed() {
        let (tmp, lib) = library_with(&["A", "B"]);
        let to = tmp.path().join("Other");
        let mut seen = Vec::new();
        move_with(lib.root(), &to, None, &mut |p| seen.push(p), &cross_volume).unwrap();
        assert!(lib.list().unwrap().is_empty());
        let disk = std::fs::read(to.join("B.jellybean/disks/disk0.img")).unwrap();
        assert_eq!(disk, vec![7u8; 3 * CHUNK + 5]);
        assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
        assert!(seen.len() > 4, "progress during the copy: {seen:?}");
    }

    #[test]
    fn a_failed_move_puts_everything_back() {
        let (tmp, lib) = library_with(&["A", "B"]);
        let to = tmp.path().join("Other");
        // A is renamed, B fails: A must come back.
        let flaky = |a: &Path, b: &Path| {
            if a.ends_with("B.jellybean") {
                Err(std::io::Error::other("disk full"))
            } else {
                std::fs::rename(a, b)
            }
        };
        let e = move_with(lib.root(), &to, None, &mut |_| {}, &flaky).unwrap_err();
        assert!(e.to_string().contains("disk full"), "{e}");
        assert_eq!(lib.list().unwrap().len(), 2);
        assert!(!to.join("A.jellybean").exists());

        // Across volumes, a half copy is removed and the originals stay.
        std::fs::set_permissions(
            lib.root().join("B.jellybean/disks/disk0.img"),
            std::os::unix::fs::PermissionsExt::from_mode(0o000),
        )
        .unwrap();
        assert!(move_with(lib.root(), &to, None, &mut |_| {}, &cross_volume).is_err());
        assert_eq!(lib.list().unwrap().len(), 2);
        assert!(!to.join("A.jellybean").exists() && !to.join("B.jellybean").exists());
    }

    #[test]
    fn copy_keeps_contents_holes_and_skips_sockets() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(src.join("run")).unwrap();
        let mut data = vec![0u8; 4 * CHUNK];
        data[CHUNK + 3] = 9;
        data.extend_from_slice(b"tail");
        std::fs::write(src.join("disk.img"), &data).unwrap();
        // A file that ends in a hole.
        let f = std::fs::File::create(src.join("sparse.img")).unwrap();
        f.set_len(5 * CHUNK as u64).unwrap();
        let _sock = std::os::unix::net::UnixListener::bind(src.join("run/qmp.sock")).unwrap();

        let dest = tmp.path().join("dest");
        let mut last = 0;
        copy_dir(&src, &dest, &mut |n| last = n).unwrap();
        assert_eq!(std::fs::read(dest.join("disk.img")).unwrap(), data);
        assert_eq!(
            std::fs::metadata(dest.join("sparse.img")).unwrap().len(),
            5 * CHUNK as u64
        );
        assert!(dest.join("run").is_dir());
        assert!(!dest.join("run/qmp.sock").exists());
        assert_eq!(last, (data.len() + 5 * CHUNK) as u64);
    }

    #[test]
    fn linked_clones_follow_their_base_disk() {
        let Some(img) = crate::disk::tests::real_qemu_img() else {
            return;
        };
        let (tmp, lib) = library_with(&["Base", "Clone"]);
        let base = lib.root().join("Base.jellybean/disks/disk0.qcow2");
        img.create_qcow2(&base, 1).unwrap();
        let overlay = lib.root().join("Clone.jellybean/disks/disk0.qcow2");
        img.create_overlay(&overlay, &base).unwrap();

        let to = tmp.path().join("Moved");
        move_library(lib.root(), &to, Some(&img), &mut |_| {}).unwrap();
        let info = img
            .info(&to.join("Clone.jellybean/disks/disk0.qcow2"))
            .unwrap();
        assert_eq!(
            PathBuf::from(info.backing_file.unwrap()),
            std::fs::canonicalize(&to)
                .unwrap()
                .join("Base.jellybean/disks/disk0.qcow2")
        );
        assert_eq!(info.backing_format.as_deref(), Some("qcow2"));
    }
}
