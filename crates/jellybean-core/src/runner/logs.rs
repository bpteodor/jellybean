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
pub fn new_log(logs_dir: &Path, now: SystemTime, header: &str) -> Result<(PathBuf, File)> {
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
    prune(logs_dir, KEEP_LOGS)?;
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
    fn formats_utc_timestamps() {
        assert_eq!(timestamp(UNIX_EPOCH), "19700101-000000");
        let t = UNIX_EPOCH + Duration::from_secs(1_797_951_360);
        assert_eq!(timestamp(t), "20261222-145600");
        let leap = UNIX_EPOCH + Duration::from_secs(951_782_400 + 3661); // 2000-02-29 01:01:01
        assert_eq!(timestamp(leap), "20000229-010101");
    }

    #[test]
    fn keeps_the_newest_five() {
        let tmp = tempfile::tempdir().unwrap();
        let t0 = UNIX_EPOCH + Duration::from_secs(1_797_951_360);
        let mut made = vec![];
        for i in 0..7 {
            // Two starts in the same second get -2.
            let t = t0 + Duration::from_secs(i / 2);
            made.push(new_log(tmp.path(), t, "# header\n").unwrap().0);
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
