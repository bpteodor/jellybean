//! QEMU log files in `logs/`: one per start, the newest few kept.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Result;

/// How many `qemu-*.log` files a bundle keeps.
pub const KEEP_LOGS: usize = 5;

/// `YYYYMMDD-HHMMSS` in UTC for `t`.
pub fn timestamp(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rem) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil_from_days(days as i64);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Days since 1970-01-01 → (year, month, day). Howard Hinnant's algorithm.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Creates `logs/qemu-<timestamp>.log` (with `-2`, `-3`, … if taken), writes a header
/// with the command line, and deletes all but the newest [`KEEP_LOGS`] logs.
pub fn new_log(
    logs_dir: &Path,
    now: SystemTime,
    header: &str,
    keep: usize,
) -> Result<(PathBuf, File)> {
    std::fs::create_dir_all(logs_dir)?;
    let stamp = timestamp(now);
    let mut n = 1;
    let (path, mut file) = loop {
        let name = if n == 1 {
            format!("qemu-{stamp}.log")
        } else {
            format!("qemu-{stamp}-{n}.log")
        };
        let path = logs_dir.join(name);
        match File::options().write(true).create_new(true).open(&path) {
            Ok(f) => break (path, f),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e.into()),
        }
    };
    file.write_all(header.as_bytes())?;
    file.flush()?;
    prune(logs_dir, keep.max(1))?;
    Ok((path, file))
}

/// Deletes the oldest `qemu-*.log` files so at most `keep` remain. Names sort by time.
pub fn prune(logs_dir: &Path, keep: usize) -> Result<()> {
    let mut logs: Vec<(String, PathBuf)> = std::fs::read_dir(logs_dir)?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_owned();
            (name.starts_with("qemu-") && name.ends_with(".log"))
                .then(|| (sort_key(&name), e.path()))
        })
        .collect();
    logs.sort();
    let excess = logs.len().saturating_sub(keep);
    for (_, path) in logs.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}

/// `qemu-20261222-101500-3.log` sorts after `…-2.log` and before `…-10.log`.
fn sort_key(name: &str) -> String {
    let stem = name.trim_start_matches("qemu-").trim_end_matches(".log");
    let (stamp, n) = match stem.get(15..).and_then(|s| s.strip_prefix('-')) {
        Some(n) => (&stem[..15], n.parse::<u32>().unwrap_or(0)),
        None => (stem, 1),
    };
    format!("{stamp}-{n:06}")
}

/// The newest `qemu-*.log` in `logs_dir` (by the timestamp in its name).
pub fn newest_log(logs_dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(logs_dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            (name.starts_with("qemu-") && name.ends_with(".log"))
                .then(|| (sort_key(&name), e.path()))
        })
        .max()
        .map(|(_, p)| p)
}

/// When the VM was last started, as `YYYY-MM-DDTHH:MM:SSZ`: the timestamp in the name of the
/// newest `qemu-*.log` in `logs_dir`. `None` when it was never started (or the logs are gone).
pub fn last_started(logs_dir: &Path) -> Option<String> {
    std::fs::read_dir(logs_dir)
        .ok()?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("qemu-") && n.ends_with(".log"))
        .filter_map(|n| iso_stamp(&sort_key(&n)))
        .max()
}

/// `YYYYMMDD-HHMMSS…` → `YYYY-MM-DDTHH:MM:SSZ`, or `None` if it isn't a timestamp.
fn iso_stamp(key: &str) -> Option<String> {
    let s = key.get(..15)?.as_bytes();
    let ok = s.iter().enumerate().all(|(i, b)| {
        if i == 8 {
            *b == b'-'
        } else {
            b.is_ascii_digit()
        }
    });
    if !ok {
        return None;
    }
    let p = |r: std::ops::Range<usize>| std::str::from_utf8(&s[r]).ok();
    Some(format!(
        "{}-{}-{}T{}:{}:{}Z",
        p(0..4)?,
        p(4..6)?,
        p(6..8)?,
        p(9..11)?,
        p(11..13)?,
        p(13..15)?
    ))
}

/// One QEMU log of a VM.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct LogFile {
    /// File name, e.g. `qemu-20261223-174437.log`.
    pub name: String,
    /// When that start happened (`YYYY-MM-DDTHH:MM:SSZ`), from the name.
    pub started: Option<String>,
    #[specta(type = f64)]
    pub size: u64,
}

/// The text of a log; `truncated` when only its end is included.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct LogText {
    pub text: String,
    pub truncated: bool,
}

/// The `qemu-*.log` files in `logs_dir`, newest first.
pub fn list_logs(logs_dir: &Path) -> Vec<LogFile> {
    let Ok(dir) = std::fs::read_dir(logs_dir) else {
        return Vec::new();
    };
    let mut logs: Vec<(String, LogFile)> = dir
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if !is_log_name(&name) || !e.file_type().ok()?.is_file() {
                return None;
            }
            let size = e.metadata().map_or(0, |m| m.len());
            let key = sort_key(&name);
            let started = iso_stamp(&key);
            Some((
                key,
                LogFile {
                    name,
                    started,
                    size,
                },
            ))
        })
        .collect();
    logs.sort_by(|a, b| b.0.cmp(&a.0));
    logs.into_iter().map(|(_, l)| l).collect()
}

/// A plain `qemu-*.log` file name (no folders).
fn is_log_name(name: &str) -> bool {
    name.starts_with("qemu-")
        && name.ends_with(".log")
        && !name.contains(['/', '\\'])
        && name != "."
        && name != ".."
}

/// The log `name` in `logs_dir`: all of it, or its last `max_bytes` (from a line start).
pub fn read_log(logs_dir: &Path, name: &str, max_bytes: u64) -> Result<LogText> {
    use std::io::{Read, Seek, SeekFrom};
    if !is_log_name(name) {
        return Err(crate::Error::NotFound(format!("{name} is not a QEMU log.")));
    }
    let path = logs_dir.join(name);
    let mut file = File::open(&path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => crate::Error::NotFound(format!(
            "The log {name} is gone (only the newest are kept)."
        )),
        _ => e.into(),
    })?;
    let len = file.metadata()?.len();
    let truncated = len > max_bytes;
    if truncated {
        file.seek(SeekFrom::Start(len - max_bytes))?;
    }
    let mut bytes = Vec::new();
    file.take(max_bytes).read_to_end(&mut bytes)?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if truncated {
        // Start at a whole line.
        if let Some(i) = text.find('\n') {
            text.drain(..=i);
        }
    }
    Ok(LogText { text, truncated })
}

/// The last `n` lines of the file at `path` (empty if it can't be read).
pub fn tail_lines(path: &Path, n: usize) -> Vec<String> {
    let text = std::fs::read(path).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..]
        .iter()
        .map(|l| (*l).to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn lists_and_reads_logs_but_nothing_else() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        std::fs::write(dir.join("qemu-20261223-100000.log"), "# old\n").unwrap();
        std::fs::write(dir.join("qemu-20261223-110000.log"), "a\nb\nccc\n").unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        std::fs::create_dir(dir.join("qemu-dir.log")).unwrap();
        let logs = list_logs(dir);
        let names: Vec<_> = logs.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            ["qemu-20261223-110000.log", "qemu-20261223-100000.log"]
        );
        assert_eq!(logs[0].started.as_deref(), Some("2026-12-23T11:00:00Z"));
        assert_eq!(logs[0].size, 8);
        assert!(list_logs(&dir.join("missing")).is_empty());

        let all = read_log(dir, "qemu-20261223-110000.log", 1000).unwrap();
        assert_eq!(
            all,
            LogText {
                text: "a\nb\nccc\n".into(),
                truncated: false
            }
        );
        // The end, from a whole line.
        let end = read_log(dir, "qemu-20261223-110000.log", 5).unwrap();
        assert_eq!(
            end,
            LogText {
                text: "ccc\n".into(),
                truncated: true
            }
        );

        for bad in ["notes.txt", "../qemu-x.log", "qemu-../../etc.log"] {
            assert!(read_log(dir, bad, 100).is_err(), "{bad}");
        }
        let gone = read_log(dir, "qemu-20200101-000000.log", 100).unwrap_err();
        assert!(gone.to_string().contains("is gone"), "{gone}");
    }

    #[test]
    fn formats_utc_timestamps() {
        assert_eq!(timestamp(UNIX_EPOCH), "19700101-000000");
        let t = UNIX_EPOCH + Duration::from_secs(1_797_951_360);
        assert_eq!(timestamp(t), "20261222-145600");
        let leap = UNIX_EPOCH + Duration::from_secs(951_782_400 + 3661); // 2000-02-29 01:01:01
        assert_eq!(timestamp(leap), "20000229-010101");
    }

    #[test]
    fn last_started_reads_the_newest_log_name() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(last_started(&tmp.path().join("missing")), None);
        assert_eq!(last_started(tmp.path()), None);
        for name in [
            "qemu-20261221-090000.log",
            "qemu-20261222-101500.log",
            "qemu-20261222-101500-2.log",
            "notes.txt",
            "qemu-garbage.log",
        ] {
            std::fs::write(tmp.path().join(name), "").unwrap();
        }
        assert_eq!(
            last_started(tmp.path()).as_deref(),
            Some("2026-12-22T10:15:00Z")
        );
    }

    #[test]
    fn newest_log_by_name() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(newest_log(tmp.path()), None);
        for name in [
            "qemu-20261222-101500-2.log",
            "qemu-20261222-101500-10.log",
            "qemu-20261221-235959.log",
            "other.log",
        ] {
            std::fs::write(tmp.path().join(name), "").unwrap();
        }
        assert_eq!(
            newest_log(tmp.path()).unwrap(),
            tmp.path().join("qemu-20261222-101500-10.log")
        );
    }

    #[test]
    fn last_started_ignores_only_garbage() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("qemu-x.log"), "").unwrap();
        assert_eq!(last_started(tmp.path()), None);
    }

    #[test]
    fn keeps_the_newest_five() {
        let tmp = tempfile::tempdir().unwrap();
        let t0 = UNIX_EPOCH + Duration::from_secs(1_797_951_360);
        let mut made = vec![];
        for i in 0..7 {
            // Two starts in the same second get -2.
            let t = t0 + Duration::from_secs(i / 2);
            made.push(new_log(tmp.path(), t, "# header\n", KEEP_LOGS).unwrap().0);
        }
        let mut left: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        left.sort();
        let mut want = made[2..].to_vec();
        want.sort();
        assert_eq!(left, want);
        assert!(made[1]
            .to_string_lossy()
            .ends_with("qemu-20261222-145600-2.log"));
        assert_eq!(std::fs::read_to_string(&made[6]).unwrap(), "# header\n");
    }

    #[test]
    fn sort_key_orders_suffixes_numerically() {
        let mut names = [
            "qemu-20261222-101500-10.log",
            "qemu-20261222-101500.log",
            "qemu-20261222-101500-2.log",
        ];
        names.sort_by_key(|n| sort_key(n));
        assert_eq!(
            names,
            [
                "qemu-20261222-101500.log",
                "qemu-20261222-101500-2.log",
                "qemu-20261222-101500-10.log"
            ]
        );
    }

    #[test]
    fn tails_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("l.log");
        std::fs::write(&p, "a\nb\nc\n").unwrap();
        assert_eq!(tail_lines(&p, 2), ["b", "c"]);
        assert_eq!(tail_lines(&p, 10), ["a", "b", "c"]);
        assert!(tail_lines(&tmp.path().join("none"), 3).is_empty());
    }
}
