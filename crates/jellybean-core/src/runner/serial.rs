//! Following a VM's `run/serial.log` as QEMU writes it.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

/// How much existing output the first read returns.
pub const BACKLOG_BYTES: u64 = 64 * 1024;

/// The most one read returns; the rest comes with the next read.
pub const MAX_CHUNK_BYTES: u64 = 256 * 1024;

/// New serial output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerialChunk {
    pub text: String,
    /// The log was truncated (QEMU booted again): earlier output is gone.
    pub reset: bool,
}

/// Reads what was appended to a serial log since the last read.
#[derive(Debug)]
pub struct SerialTail {
    path: PathBuf,
    /// Where the next read starts; `None` before the first read.
    offset: Option<u64>,
    /// The start of a UTF-8 sequence split across reads.
    pending: Vec<u8>,
}

impl SerialTail {
    pub fn new(path: impl Into<PathBuf>) -> SerialTail {
        SerialTail {
            path: path.into(),
            offset: None,
            pending: Vec::new(),
        }
    }

    /// The output appended since the last call (the first call returns up to
    /// [`BACKLOG_BYTES`] of what is already there). `None` when there is nothing new.
    /// A missing file counts as empty.
    pub fn read_new(&mut self) -> std::io::Result<Option<SerialChunk>> {
        let mut file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                // QEMU has not created it yet, or the bundle was cleaned: start over.
                let reset = self.offset.is_some_and(|o| o > 0);
                self.offset = Some(0);
                self.pending.clear();
                return Ok(reset.then(|| SerialChunk {
                    text: String::new(),
                    reset: true,
                }));
            }
            Err(e) => return Err(e),
        };
        let len = file.metadata()?.len();
        let mut reset = false;
        let start = match self.offset {
            None => len.saturating_sub(BACKLOG_BYTES),
            Some(o) if o > len => {
                reset = true;
                self.pending.clear();
                0
            }
            Some(o) => o,
        };
        let want = (len - start).min(MAX_CHUNK_BYTES);
        let mut bytes = Vec::with_capacity(want as usize);
        file.seek(SeekFrom::Start(start))?;
        file.take(want).read_to_end(&mut bytes)?;
        self.offset = Some(start + bytes.len() as u64);
        if bytes.is_empty() && !reset {
            return Ok(None);
        }
        self.pending.extend_from_slice(&bytes);
        let text = take_text(&mut self.pending);
        if text.is_empty() && !reset {
            return Ok(None);
        }
        Ok(Some(SerialChunk { text, reset }))
    }
}

/// Decodes `buf` as UTF-8, replacing invalid bytes with U+FFFD, and leaves an
/// incomplete sequence at the end in `buf` for the next read.
fn take_text(buf: &mut Vec<u8>) -> String {
    let mut out = String::new();
    loop {
        match std::str::from_utf8(buf) {
            Ok(s) => {
                out.push_str(s);
                buf.clear();
                return out;
            }
            Err(e) => {
                let good = e.valid_up_to();
                out.push_str(std::str::from_utf8(&buf[..good]).expect("checked valid"));
                match e.error_len() {
                    None => {
                        buf.drain(..good);
                        return out;
                    }
                    Some(n) => {
                        out.push(char::REPLACEMENT_CHARACTER);
                        buf.drain(..good + n);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn append(path: &std::path::Path, bytes: &[u8]) {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .unwrap();
        f.write_all(bytes).unwrap();
    }

    fn text(t: &mut SerialTail) -> Option<String> {
        t.read_new().unwrap().map(|c| c.text)
    }

    #[test]
    fn follows_appends_including_partial_lines() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("serial.log");
        let mut t = SerialTail::new(&log);
        assert_eq!(t.read_new().unwrap(), None, "missing file is empty");
        append(&log, b"Booting...\n");
        assert_eq!(text(&mut t).as_deref(), Some("Booting...\n"));
        assert_eq!(t.read_new().unwrap(), None);
        append(&log, b"localhost login: ");
        assert_eq!(text(&mut t).as_deref(), Some("localhost login: "));
    }

    #[test]
    fn first_read_returns_the_backlog_tail() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("serial.log");
        let old = vec![b'a'; (BACKLOG_BYTES + 10) as usize];
        append(&log, &old);
        let mut t = SerialTail::new(&log);
        assert_eq!(text(&mut t).unwrap().len(), BACKLOG_BYTES as usize);
    }

    #[test]
    fn truncation_resets() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("serial.log");
        append(&log, b"first boot, a long line\n");
        let mut t = SerialTail::new(&log);
        text(&mut t);
        std::fs::write(&log, b"second\n").unwrap();
        assert_eq!(
            t.read_new().unwrap(),
            Some(SerialChunk {
                text: "second\n".into(),
                reset: true
            })
        );
        std::fs::remove_file(&log).unwrap();
        assert!(t.read_new().unwrap().unwrap().reset);
        assert_eq!(t.read_new().unwrap(), None);
    }

    #[test]
    fn split_utf8_waits_for_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("serial.log");
        let mut t = SerialTail::new(&log);
        let e = "é".as_bytes();
        append(&log, &[b'x', e[0]]);
        assert_eq!(text(&mut t).as_deref(), Some("x"));
        append(&log, &[e[1], 0xff, b'y']);
        assert_eq!(text(&mut t).as_deref(), Some("é\u{FFFD}y"));
    }

    #[test]
    fn big_bursts_come_in_pieces() {
        let tmp = tempfile::tempdir().unwrap();
        let log = tmp.path().join("serial.log");
        let mut t = SerialTail::new(&log);
        assert_eq!(t.read_new().unwrap(), None);
        append(&log, &vec![b'z'; (MAX_CHUNK_BYTES + 5) as usize]);
        assert_eq!(text(&mut t).unwrap().len(), MAX_CHUNK_BYTES as usize);
        assert_eq!(text(&mut t).unwrap().len(), 5);
    }
}
