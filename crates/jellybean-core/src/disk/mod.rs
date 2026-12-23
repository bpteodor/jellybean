//! Disk images, through `qemu-img` (argument vectors only).

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::host::run::run_capture;
use crate::{Error, Result};

const GIB: u64 = 1024 * 1024 * 1024;

/// What `qemu-img info` says about an image. Sizes are in bytes.
///
/// Byte counts are `u64` in Rust and `number` in TypeScript: exact up to 8 PiB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DiskInfo {
    /// `qcow2`, `raw`, `vmdk`, `vdi`, …
    pub format: String,
    /// Size the guest sees.
    #[serde(alias = "virtual-size")]
    #[specta(type = f64)]
    pub virtual_size: u64,
    /// Space used on the host (absent for some formats and file systems).
    #[serde(alias = "actual-size", default)]
    #[specta(type = Option<f64>)]
    pub actual_size: Option<u64>,
    /// The backing file as written in the image, if it has one.
    #[serde(alias = "backing-filename", default)]
    pub backing_file: Option<String>,
    /// The backing file's format, if it has one.
    #[serde(alias = "backing-filename-format", default)]
    pub backing_format: Option<String>,
}

/// Parses `qemu-img info --output=json` output.
pub fn parse_info(json: &str) -> Result<DiskInfo> {
    serde_json::from_str(json)
        .map_err(|e| Error::Qemu(format!("Unexpected qemu-img info output: {e}")))
}

/// One internal snapshot of a qcow2 image, as `qemu-img info` reports it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Default)]
pub struct ImageSnapshot {
    pub id: String,
    pub name: String,
    /// Bytes of saved memory and device state; 0 for a disk-only snapshot.
    #[serde(rename = "vm-state-size", default)]
    pub vm_state_size: u64,
    /// When it was taken, seconds since the Unix epoch.
    #[serde(rename = "date-sec", default)]
    pub date_sec: u64,
    /// The nanoseconds of `date_sec`.
    #[serde(rename = "date-nsec", default)]
    pub date_nsec: u64,
}

/// What [`QemuImg::snapshot`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotOp {
    Create,
    Apply,
    Delete,
}

/// The `snapshots` of `qemu-img info --output=json` (none when the key is absent).
pub fn parse_snapshots(json: &str) -> Result<Vec<ImageSnapshot>> {
    #[derive(Deserialize)]
    struct Info {
        #[serde(default)]
        snapshots: Vec<ImageSnapshot>,
    }
    serde_json::from_str::<Info>(json)
        .map(|i| i.snapshots)
        .map_err(|e| Error::Qemu(format!("Unexpected qemu-img info output: {e}")))
}

/// A `qemu-img` binary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QemuImg {
    bin: PathBuf,
}

impl QemuImg {
    pub fn new(bin: impl Into<PathBuf>) -> QemuImg {
        QemuImg { bin: bin.into() }
    }

    /// Creates an empty, thin-provisioned qcow2 image of `size_gib` GiB.
    /// Refuses to overwrite an existing file (`qemu-img` itself would).
    pub fn create_qcow2(&self, path: &Path, size_gib: u32) -> Result<()> {
        if size_gib == 0 {
            return Err(Error::InvalidConfig(
                "A disk must be at least 1 GiB.".into(),
            ));
        }
        if path.exists() {
            return Err(Error::InvalidConfig(format!(
                "{} already exists.",
                path.display()
            )));
        }
        let size = (u64::from(size_gib) * GIB).to_string();
        run_capture(
            &self.bin,
            &[
                "create".as_ref(),
                "-q".as_ref(),
                "-f".as_ref(),
                "qcow2".as_ref(),
                path.as_os_str(),
                size.as_ref(),
            ],
        )?;
        Ok(())
    }

    /// Creates a qcow2 overlay at `path` on top of `backing` (a linked clone): the new
    /// image starts empty and reads everything it doesn't have from `backing`, which
    /// must then never change. `backing` is stored as an absolute path.
    pub fn create_overlay(&self, path: &Path, backing: &Path) -> Result<()> {
        if path.exists() {
            return Err(Error::InvalidConfig(format!(
                "{} already exists.",
                path.display()
            )));
        }
        let backing = std::fs::canonicalize(backing)?;
        let format = self.info(&backing)?.format;
        run_capture(
            &self.bin,
            &[
                "create".as_ref(),
                "-q".as_ref(),
                "-f".as_ref(),
                "qcow2".as_ref(),
                "-b".as_ref(),
                backing.as_os_str(),
                "-F".as_ref(),
                format.as_ref(),
                path.as_os_str(),
            ],
        )?;
        Ok(())
    }

    /// Points the overlay at `path` to `backing`, which must hold the same data as its
    /// old backing file (the file was moved): only the image header changes.
    pub fn rebase_moved(&self, path: &Path, backing: &Path, format: &str) -> Result<()> {
        run_capture(
            &self.bin,
            &[
                "rebase".as_ref(),
                "-u".as_ref(),
                "-b".as_ref(),
                backing.as_os_str(),
                "-F".as_ref(),
                format.as_ref(),
                path.as_os_str(),
            ],
        )?;
        Ok(())
    }

    /// Reads format and sizes of an image. Uses `-U` (force-share) so it also
    /// works while a VM has the image open.
    pub fn info(&self, path: &Path) -> Result<DiskInfo> {
        let out = run_capture(
            &self.bin,
            &[
                "info".as_ref(),
                "-U".as_ref(),
                "--output=json".as_ref(),
                path.as_os_str(),
            ],
        )?;
        parse_info(&out)
    }

    /// The internal snapshots stored in a qcow2 image (`-U`: also while a VM runs).
    pub fn snapshots(&self, path: &Path) -> Result<Vec<ImageSnapshot>> {
        let out = run_capture(
            &self.bin,
            &[
                "info".as_ref(),
                "-U".as_ref(),
                "--output=json".as_ref(),
                path.as_os_str(),
            ],
        )?;
        parse_snapshots(&out)
    }

    /// Creates (`-c`), applies (`-a`) or deletes (`-d`) internal snapshot `tag` of a qcow2
    /// image. The image must not be in use by a running VM.
    pub fn snapshot(&self, op: SnapshotOp, path: &Path, tag: &str) -> Result<()> {
        let flag = match op {
            SnapshotOp::Create => "-c",
            SnapshotOp::Apply => "-a",
            SnapshotOp::Delete => "-d",
        };
        run_capture(
            &self.bin,
            &[
                "snapshot".as_ref(),
                "-q".as_ref(),
                flag.as_ref(),
                tag.as_ref(),
                path.as_os_str(),
            ],
        )?;
        Ok(())
    }

    /// Grows an image to `new_size` bytes. Shrinking is refused (it would cut off
    /// guest data); the same size is a no-op. The caller makes sure the VM is stopped.
    pub fn resize(&self, path: &Path, new_size: u64) -> Result<()> {
        let info = self.info(path)?;
        if new_size < info.virtual_size {
            return Err(Error::InvalidConfig(format!(
                "Disks can only grow: {} is smaller than the current {}.",
                format_size(new_size),
                format_size(info.virtual_size)
            )));
        }
        if new_size == info.virtual_size {
            return Ok(());
        }
        let size = new_size.to_string();
        run_capture(
            &self.bin,
            &[
                "resize".as_ref(),
                "-q".as_ref(),
                "-f".as_ref(),
                info.format.as_ref(),
                path.as_os_str(),
                size.as_ref(),
            ],
        )?;
        Ok(())
    }
}

impl QemuImg {
    /// Converts `src` (raw, vmdk, vdi, qcow2, … — whatever `qemu-img` detects) into a
    /// new qcow2 image at `dst`, calling `on_progress` with 0–100 as it goes.
    ///
    /// Writes `dst` with a `.part` suffix first and renames it when done, so a failed
    /// or interrupted import never leaves a half image under the final name.
    pub fn convert_to_qcow2(
        &self,
        src: &Path,
        dst: &Path,
        mut on_progress: impl FnMut(f32),
    ) -> Result<()> {
        if dst.exists() {
            return Err(Error::InvalidConfig(format!(
                "{} already exists.",
                dst.display()
            )));
        }
        let src_format = self.info(src)?.format;
        let mut part = dst.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        let args: [&OsStr; 8] = [
            "convert".as_ref(),
            "-p".as_ref(),
            "-f".as_ref(),
            src_format.as_ref(),
            "-O".as_ref(),
            "qcow2".as_ref(),
            src.as_os_str(),
            part.as_os_str(),
        ];
        let result = run_with_progress(&self.bin, &args, &mut on_progress)
            .and_then(|()| std::fs::rename(&part, dst).map_err(Error::from));
        if result.is_err() {
            let _ = std::fs::remove_file(&part);
        } else {
            on_progress(100.0);
        }
        result
    }
}

/// Output of a running `qemu-img`, read on helper threads.
enum Output {
    Progress(f32),
    Text(String),
}

/// Runs `program args…`, reporting `(NN.NN/100%)` progress from stdout or stderr.
/// A non-zero exit becomes [`Error::Qemu`] with the non-progress output.
fn run_with_progress(
    program: &Path,
    args: &[&OsStr],
    on_progress: &mut dyn FnMut(f32),
) -> Result<()> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (tx, rx) = mpsc::channel();
    let readers: Vec<_> = [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .map(|stream| {
        let tx = tx.clone();
        std::thread::spawn(move || read_progress(stream, &tx))
    })
    .collect();
    drop(tx);

    let mut text = String::new();
    for out in rx {
        match out {
            Output::Progress(p) => on_progress(p),
            Output::Text(t) => text.push_str(&t),
        }
    }
    for r in readers {
        let _ = r.join();
    }
    let status = child.wait()?;
    if !status.success() {
        return Err(Error::Qemu(format!(
            "qemu-img {} failed ({status}): {}",
            args.first()
                .map(|a| a.to_string_lossy())
                .unwrap_or_default(),
            text.trim()
        )));
    }
    Ok(())
}

/// Splits a stream on `\r` and `\n`, sending progress values and other text.
fn read_progress(mut stream: impl Read, tx: &mpsc::Sender<Output>) {
    let mut buf = [0u8; 4096];
    let mut line = Vec::new();
    let flush = |line: &mut Vec<u8>| {
        let s = String::from_utf8_lossy(line).into_owned();
        line.clear();
        let msg = match parse_progress(&s) {
            Some(p) => Output::Progress(p),
            None if s.trim().is_empty() => return,
            None => Output::Text(s + "\n"),
        };
        let _ = tx.send(msg);
    };
    while let Ok(n) = stream.read(&mut buf) {
        if n == 0 {
            break;
        }
        for &b in &buf[..n] {
            if b == b'\r' || b == b'\n' {
                flush(&mut line);
            } else {
                line.push(b);
            }
        }
    }
    flush(&mut line);
}

/// Parses one `    (12.50/100%)` progress line from `qemu-img -p`.
pub fn parse_progress(line: &str) -> Option<f32> {
    let inner = line.trim().strip_prefix('(')?.strip_suffix("/100%)")?;
    let p: f32 = inner.parse().ok()?;
    (0.0..=100.0).contains(&p).then_some(p)
}

/// `3 GiB`, `1.5 GiB`, `512 MiB`.
pub fn format_size(bytes: u64) -> String {
    const MIB: u64 = 1024 * 1024;
    if bytes >= GIB {
        let g = bytes as f64 / GIB as f64;
        if bytes.is_multiple_of(GIB) {
            format!("{g:.0} GiB")
        } else {
            format!("{g:.1} GiB")
        }
    } else {
        format!("{} MiB", bytes.div_ceil(MIB))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::host::{QemuBinaries, SearchPaths};

    /// The real `qemu-img`, or `None` (and a note) when QEMU isn't installed.
    pub(crate) fn real_qemu_img() -> Option<QemuImg> {
        let bins = QemuBinaries::find(&SearchPaths::from_env(None, None));
        if bins.img.is_none() {
            eprintln!("qemu-img not found: skipping integration test");
        }
        bins.img.map(QemuImg::new)
    }

    #[test]
    fn snapshots_are_created_listed_applied_and_deleted() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let disk = tmp.path().join("d.qcow2");
        img.create_qcow2(&disk, 1).unwrap();
        assert!(img.snapshots(&disk).unwrap().is_empty());
        img.snapshot(SnapshotOp::Create, &disk, "before update")
            .unwrap();
        img.snapshot(SnapshotOp::Create, &disk, "after").unwrap();
        let list = img.snapshots(&disk).unwrap();
        let names: Vec<_> = list.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["before update", "after"]);
        assert_eq!(list[0].vm_state_size, 0);
        assert!(list[0].date_sec > 1_700_000_000);
        img.snapshot(SnapshotOp::Apply, &disk, "before update")
            .unwrap();
        img.snapshot(SnapshotOp::Delete, &disk, "after").unwrap();
        assert_eq!(img.snapshots(&disk).unwrap().len(), 1);
        assert!(matches!(
            img.snapshot(SnapshotOp::Apply, &disk, "gone"),
            Err(Error::Qemu(_))
        ));
    }

    #[test]
    fn parses_snapshot_lists() {
        let json = r#"{"format": "qcow2", "snapshots": [{"icount": 0, "vm-clock-nsec": 5, "name": "first",
            "date-sec": 1798026158, "date-nsec": 353707000, "vm-clock-sec": 0, "id": "1", "vm-state-size": 4096}]}"#;
        assert_eq!(
            parse_snapshots(json).unwrap(),
            [ImageSnapshot {
                id: "1".into(),
                name: "first".into(),
                vm_state_size: 4096,
                date_sec: 1798026158,
                date_nsec: 353707000
            }]
        );
        assert!(parse_snapshots(r#"{"format": "raw"}"#).unwrap().is_empty());
        assert!(parse_snapshots("nope").is_err());
    }

    #[test]
    fn create_rejects_zero_size_and_existing_files() {
        let img = QemuImg::new("/nonexistent/qemu-img");
        let tmp = tempfile::tempdir().unwrap();
        assert!(img.create_qcow2(&tmp.path().join("a.qcow2"), 0).is_err());
        let existing = tmp.path().join("b.qcow2");
        std::fs::write(&existing, "keep").unwrap();
        let e = img.create_qcow2(&existing, 1).unwrap_err();
        assert!(e.to_string().contains("already exists"), "{e}");
        assert_eq!(std::fs::read_to_string(existing).unwrap(), "keep");
    }

    const INFO_QCOW2: &str = r#"{
        "children": [{"name": "file", "info": {"virtual-size": 197120, "format": "file"}}],
        "virtual-size": 1073741824,
        "filename": "/tmp/o.qcow2",
        "cluster-size": 65536,
        "format": "qcow2",
        "actual-size": 200704,
        "backing-filename-format": "qcow2",
        "full-backing-filename": "/tmp/t.qcow2",
        "backing-filename": "t.qcow2",
        "dirty-flag": false
    }"#;

    #[test]
    fn parses_info_json() {
        let i = parse_info(INFO_QCOW2).unwrap();
        assert_eq!(i.format, "qcow2");
        assert_eq!(i.virtual_size, 1 << 30);
        assert_eq!(i.actual_size, Some(200704));
        assert_eq!(i.backing_file.as_deref(), Some("t.qcow2"));
    }

    #[test]
    fn parses_info_without_optional_fields() {
        let i = parse_info(r#"{"format":"raw","virtual-size":512}"#).unwrap();
        assert_eq!((i.actual_size, i.backing_file), (None, None));
        assert!(parse_info("not json").is_err());
    }

    #[test]
    fn info_with_real_qemu_img() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("d.qcow2");
        img.create_qcow2(&path, 3).unwrap();
        let i = img.info(&path).unwrap();
        assert_eq!(i.format, "qcow2");
        assert_eq!(i.virtual_size, 3 * GIB);
        assert!(i.actual_size.is_some());
        assert_eq!(i.backing_file, None);
        assert!(img.info(&tmp.path().join("missing.qcow2")).is_err());
    }

    #[test]
    fn formats_sizes() {
        assert_eq!(format_size(3 * GIB), "3 GiB");
        assert_eq!(format_size(3 * GIB / 2), "1.5 GiB");
        assert_eq!(format_size(512 * 1024 * 1024), "512 MiB");
    }

    #[test]
    fn overlays_point_at_their_backing_image() {
        let Some(img) = real_qemu_img() else {
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("base.qcow2");
        img.create_qcow2(&base, 2).unwrap();
        let top = tmp.path().join("top.qcow2");
        img.create_overlay(&top, &base).unwrap();
        let info = img.info(&top).unwrap();
        assert_eq!(info.virtual_size, 2 * GIB);
        let backing = info.backing_file.unwrap();
        assert_eq!(
            std::fs::canonicalize(backing).unwrap(),
            std::fs::canonicalize(&base).unwrap()
        );
        assert!(img.create_overlay(&top, &base).is_err(), "never overwrites");
    }

    #[test]
    fn resize_grows_and_refuses_to_shrink() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("r.qcow2");
        img.create_qcow2(&path, 2).unwrap();
        img.resize(&path, 5 * GIB).unwrap();
        assert_eq!(img.info(&path).unwrap().virtual_size, 5 * GIB);
        img.resize(&path, 5 * GIB).unwrap();
        let e = img.resize(&path, GIB).unwrap_err();
        assert!(e.to_string().contains("only grow"), "{e}");
        assert_eq!(img.info(&path).unwrap().virtual_size, 5 * GIB);
    }

    #[test]
    fn parses_progress_lines() {
        assert_eq!(parse_progress("    (12.50/100%)"), Some(12.5));
        assert_eq!(parse_progress("(100.00/100%)"), Some(100.0));
        assert_eq!(parse_progress("(0.00/100%)"), Some(0.0));
        assert_eq!(parse_progress("qemu-img: error"), None);
        assert_eq!(parse_progress("(150.00/100%)"), None);
    }

    #[test]
    fn read_progress_splits_on_carriage_returns() {
        let (tx, rx) = mpsc::channel();
        let data = b"    (0.00/100%)\r    (50.00/100%)\rwarning: x\n    (100.00/100%)\r";
        read_progress(&data[..], &tx);
        drop(tx);
        let got: Vec<String> = rx
            .into_iter()
            .map(|o| match o {
                Output::Progress(p) => format!("{p}"),
                Output::Text(t) => t,
            })
            .collect();
        assert_eq!(got, ["0", "50", "warning: x\n", "100"]);
    }

    #[test]
    fn convert_raw_to_qcow2_with_progress() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("src.img");
        let data: Vec<u8> = (0..32 * 1024 * 1024u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&src, data).unwrap();
        let dst = tmp.path().join("disks/disk1.qcow2");
        std::fs::create_dir(dst.parent().unwrap()).unwrap();
        let mut seen = Vec::new();
        img.convert_to_qcow2(&src, &dst, |p| seen.push(p)).unwrap();
        let info = img.info(&dst).unwrap();
        assert_eq!(info.format, "qcow2");
        assert_eq!(info.virtual_size, 32 * 1024 * 1024);
        assert_eq!(seen.last(), Some(&100.0));
        assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{seen:?}");
        assert!(!tmp.path().join("disks/disk1.qcow2.part").exists());
        // Existing target: refused.
        assert!(img.convert_to_qcow2(&src, &dst, |_| {}).is_err());
    }

    #[test]
    fn imports_vmdk_and_vdi() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let qcow = tmp.path().join("base.qcow2");
        img.create_qcow2(&qcow, 1).unwrap();
        for fmt in ["vmdk", "vdi"] {
            let src = tmp.path().join(format!("src.{fmt}"));
            let args: [&OsStr; 6] = [
                "convert".as_ref(),
                "-O".as_ref(),
                fmt.as_ref(),
                qcow.as_os_str(),
                src.as_os_str(),
                "-q".as_ref(),
            ];
            run_capture(&img.bin, &args).unwrap();
            assert_eq!(img.info(&src).unwrap().format, fmt);
            let dst = tmp.path().join(format!("from-{fmt}.qcow2"));
            img.convert_to_qcow2(&src, &dst, |_| {}).unwrap();
            let info = img.info(&dst).unwrap();
            assert_eq!((info.format.as_str(), info.virtual_size), ("qcow2", GIB));
        }
    }

    #[test]
    fn convert_failure_leaves_nothing_behind() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let dst = tmp.path().join("out.qcow2");
        let e = img.convert_to_qcow2(&tmp.path().join("missing.vmdk"), &dst, |_| {});
        assert!(e.is_err());
        assert!(!dst.exists());
        assert!(!tmp.path().join("out.qcow2.part").exists());
    }

    #[test]
    fn create_qcow2_with_real_qemu_img() {
        let Some(img) = real_qemu_img() else { return };
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("disk0.qcow2");
        img.create_qcow2(&path, 2).unwrap();
        let head = std::fs::read(&path).unwrap();
        assert_eq!(&head[..4], b"QFI\xfb", "qcow2 magic");
        // Thin: far smaller than 2 GiB on disk.
        assert!(std::fs::metadata(&path).unwrap().len() < 10 * 1024 * 1024);
    }
}
