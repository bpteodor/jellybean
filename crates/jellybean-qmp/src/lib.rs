//! Async client for the QEMU Machine Protocol (QMP) over a unix socket.
//!
//! QMP is newline-delimited JSON. On connect QEMU sends a greeting; the client must
//! answer with `qmp_capabilities` before any other command.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;

/// How long [`Qmp::connect`] keeps retrying while QEMU starts.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

/// Everything that can go wrong talking to QEMU.
#[derive(Debug, thiserror::Error)]
pub enum QmpError {
    #[error("QMP socket error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Could not connect to QEMU at {path} within {secs} s: {last}")]
    ConnectTimeout {
        path: PathBuf,
        secs: u64,
        last: String,
    },
    #[error("Unexpected QMP message: {0}")]
    Protocol(String),
    /// QEMU answered the command with an error.
    #[error("{desc}")]
    Command { class: String, desc: String },
    #[error("QEMU closed the QMP connection.")]
    Disconnected,
}

pub type Result<T, E = QmpError> = std::result::Result<T, E>;

/// QEMU's version, from the greeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Greeting {
    pub major: u64,
    pub minor: u64,
    pub micro: u64,
}

/// A connected QMP session (capabilities negotiated).
#[derive(Debug)]
pub struct Qmp {
    greeting: Greeting,
    lines: Lines<BufReader<OwnedReadHalf>>,
    writer: OwnedWriteHalf,
}

impl Qmp {
    /// Connects to the socket at `path`, retrying for `timeout` while QEMU creates it,
    /// reads the greeting and enters command mode.
    pub async fn connect(path: &Path, timeout: Duration) -> Result<Qmp> {
        let stream = connect_retrying(path, timeout).await?;
        let (read, writer) = stream.into_split();
        let mut lines = BufReader::new(read).lines();
        let greeting = parse_greeting(&next_json(&mut lines).await?)?;
        let mut qmp = Qmp {
            greeting,
            lines,
            writer,
        };
        qmp.send(&json!({ "execute": "qmp_capabilities" })).await?;
        loop {
            let msg = next_json(&mut qmp.lines).await?;
            if msg.get("event").is_some() {
                continue;
            }
            return match reply(msg) {
                Ok(_) => Ok(qmp),
                Err(e) => Err(e),
            };
        }
    }

    /// QEMU's version.
    pub fn greeting(&self) -> &Greeting {
        &self.greeting
    }

    async fn send(&mut self, msg: &Value) -> Result<()> {
        let mut line = msg.to_string();
        line.push('\n');
        self.writer.write_all(line.as_bytes()).await?;
        Ok(())
    }
}

/// Connects, retrying every 50 ms until `timeout`. Paths too long for a unix socket
/// address (~104 bytes on macOS) are reached through a short symlink in the temp dir.
async fn connect_retrying(path: &Path, timeout: Duration) -> Result<UnixStream> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let err = match connect_once(path).await {
            Ok(s) => return Ok(s),
            Err(e) => e,
        };
        if tokio::time::Instant::now() >= deadline {
            return Err(QmpError::ConnectTimeout {
                path: path.to_owned(),
                secs: timeout.as_secs(),
                last: err.to_string(),
            });
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Longest socket path we pass to `connect` directly.
const MAX_SOCKET_PATH: usize = 100;

async fn connect_once(path: &Path) -> std::io::Result<UnixStream> {
    if path.as_os_str().len() <= MAX_SOCKET_PATH {
        return UnixStream::connect(path).await;
    }
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let link = std::env::temp_dir().join(format!(
        "jbqmp-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::os::unix::fs::symlink(path, &link)?;
    let r = UnixStream::connect(&link).await;
    let _ = std::fs::remove_file(&link);
    r
}

async fn next_json(lines: &mut Lines<BufReader<OwnedReadHalf>>) -> Result<Value> {
    let line = lines.next_line().await?.ok_or(QmpError::Disconnected)?;
    serde_json::from_str(&line).map_err(|e| QmpError::Protocol(format!("{e}: {line}")))
}

fn parse_greeting(msg: &Value) -> Result<Greeting> {
    let v = msg
        .pointer("/QMP/version/qemu")
        .ok_or_else(|| QmpError::Protocol(format!("expected a greeting, got {msg}")))?;
    let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0);
    Ok(Greeting {
        major: n("major"),
        minor: n("minor"),
        micro: n("micro"),
    })
}

/// Turns a `{"return": …}` or `{"error": …}` message into a result.
fn reply(msg: Value) -> Result<Value> {
    if let Some(err) = msg.get("error") {
        let s = |k: &str| err.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        return Err(QmpError::Command {
            class: s("class"),
            desc: s("desc"),
        });
    }
    match msg {
        Value::Object(mut m) if m.contains_key("return") => Ok(m.remove("return").unwrap()),
        other => Err(QmpError::Protocol(format!("expected a reply, got {other}"))),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use tokio::net::UnixListener;

    pub(crate) const GREETING: &str = r#"{"QMP": {"version": {"qemu": {"micro": 0, "minor": 2, "major": 11}, "package": ""}, "capabilities": ["oob"]}}"#;

    /// A fake QEMU: sends the greeting, then runs `script` on the server side.
    pub(crate) async fn fake<F, Fut>(dir: &Path, script: F) -> PathBuf
    where
        F: FnOnce(Lines<BufReader<OwnedReadHalf>>, OwnedWriteHalf) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = ()> + Send,
    {
        let path = dir.join("qmp.sock");
        let listener = UnixListener::bind(&path).unwrap();
        tokio::spawn(async move {
            let (s, _) = listener.accept().await.unwrap();
            let (r, mut w) = s.into_split();
            w.write_all(format!("{GREETING}\n").as_bytes())
                .await
                .unwrap();
            script(BufReader::new(r).lines(), w).await;
        });
        path
    }

    pub(crate) async fn expect(lines: &mut Lines<BufReader<OwnedReadHalf>>) -> Value {
        serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap()
    }

    #[tokio::test]
    async fn handshake() {
        let tmp = tempfile::tempdir().unwrap();
        let path = fake(tmp.path(), |mut lines, mut w| async move {
            let cmd = expect(&mut lines).await;
            assert_eq!(cmd["execute"], "qmp_capabilities");
            w.write_all(b"{\"return\": {}}\n").await.unwrap();
            let _ = lines.next_line().await;
        })
        .await;
        let qmp = Qmp::connect(&path, CONNECT_TIMEOUT).await.unwrap();
        assert_eq!(
            qmp.greeting(),
            &Greeting {
                major: 11,
                minor: 2,
                micro: 0
            }
        );
    }

    #[tokio::test]
    async fn retries_until_the_socket_appears() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_owned();
        let path = dir.join("qmp.sock");
        let late = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            fake(&dir, |mut lines, mut w| async move {
                expect(&mut lines).await;
                w.write_all(b"{\"return\": {}}\n").await.unwrap();
                let _ = lines.next_line().await;
            })
            .await
        });
        Qmp::connect(&path, CONNECT_TIMEOUT).await.unwrap();
        late.await.unwrap();
    }

    #[tokio::test]
    async fn gives_up_after_the_timeout() {
        let tmp = tempfile::tempdir().unwrap();
        let err = Qmp::connect(&tmp.path().join("none.sock"), Duration::from_millis(200))
            .await
            .unwrap_err();
        assert!(matches!(err, QmpError::ConnectTimeout { .. }), "{err}");
    }

    #[tokio::test]
    async fn long_socket_paths_work() {
        let tmp = tempfile::tempdir().unwrap();
        let deep = tmp.path().join("a".repeat(60)).join("b".repeat(60));
        std::fs::create_dir_all(&deep).unwrap();
        // QEMU binds a relative path from the bundle; here the long path is a link
        // to a socket bound at a short one.
        let short = fake(tmp.path(), |mut lines, mut w| async move {
            expect(&mut lines).await;
            w.write_all(b"{\"return\": {}}\n").await.unwrap();
            let _ = lines.next_line().await;
        })
        .await;
        let path = deep.join("qmp.sock");
        std::os::unix::fs::symlink(&short, &path).unwrap();
        assert!(path.as_os_str().len() > MAX_SOCKET_PATH);
        Qmp::connect(&path, CONNECT_TIMEOUT).await.unwrap();
    }

    #[tokio::test]
    async fn capabilities_error_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let path = fake(tmp.path(), |mut lines, mut w| async move {
            expect(&mut lines).await;
            w.write_all(b"{\"error\": {\"class\": \"CommandNotFound\", \"desc\": \"nope\"}}\n")
                .await
                .unwrap();
        })
        .await;
        let err = Qmp::connect(&path, CONNECT_TIMEOUT).await.unwrap_err();
        assert!(matches!(err, QmpError::Command { ref class, .. } if class == "CommandNotFound"));
    }
}
