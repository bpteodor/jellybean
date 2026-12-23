//! Async client for the QEMU Machine Protocol (QMP) over a unix socket.
//!
//! QMP is newline-delimited JSON. On connect QEMU sends a greeting; the client must
//! answer with `qmp_capabilities` before any other command.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;
use tokio::sync::{broadcast, oneshot};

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

type Pending = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Result<Value>>>>>>;

/// An asynchronous QMP event, e.g. `STOP`, `RESUME`, `SHUTDOWN`, `RESET`,
/// `DEVICE_TRAY_MOVED`.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// The event name, e.g. `SHUTDOWN`.
    pub name: String,
    /// The event's `data` object (`Null` when it has none).
    pub data: Value,
    /// When QEMU emitted it, in microseconds since the Unix epoch.
    pub timestamp_us: u64,
}

impl Event {
    fn parse(msg: &Value) -> Option<Event> {
        let name = msg.get("event")?.as_str()?.to_owned();
        let ts = msg.get("timestamp");
        let n = |k: &str| {
            ts.and_then(|t| t.get(k))
                .and_then(Value::as_u64)
                .unwrap_or(0)
        };
        Some(Event {
            name,
            data: msg.get("data").cloned().unwrap_or(Value::Null),
            timestamp_us: n("seconds") * 1_000_000 + n("microseconds"),
        })
    }
}

/// How many events a slow subscriber may fall behind before it sees `Lagged`.
const EVENT_BUFFER: usize = 256;

/// A connected QMP session (capabilities negotiated). Cheap to clone; clones share
/// the connection. Commands may be sent concurrently: replies are matched by `id`.
#[derive(Debug, Clone)]
pub struct Qmp {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    greeting: Greeting,
    writer: tokio::sync::Mutex<OwnedWriteHalf>,
    /// Replies we wait for, by id. `None` once the connection is gone.
    pending: Pending,
    next_id: AtomicU64,
    /// Kept only to hand out new receivers; the reader task owns the sender, so
    /// every receiver sees the channel close when the connection ends.
    events: Mutex<broadcast::Receiver<Event>>,
}

impl Qmp {
    /// Connects to the socket at `path`, retrying for `timeout` while QEMU creates it,
    /// reads the greeting and enters command mode.
    pub async fn connect(path: &Path, timeout: Duration) -> Result<Qmp> {
        let stream = connect_retrying(path, timeout).await?;
        let (read, mut writer) = stream.into_split();
        let mut lines = BufReader::new(read).lines();
        let greeting = parse_greeting(&next_json(&mut lines).await?)?;
        send(&mut writer, &json!({ "execute": "qmp_capabilities" })).await?;
        loop {
            let msg = next_json(&mut lines).await?;
            if msg.get("event").is_none() {
                reply(msg)?;
                break;
            }
        }
        let pending: Pending = Arc::new(Mutex::new(Some(HashMap::new())));
        let (events_tx, events_rx) = broadcast::channel(EVENT_BUFFER);
        tokio::spawn(read_loop(lines, pending.clone(), events_tx));
        Ok(Qmp {
            inner: Arc::new(Inner {
                greeting,
                writer: tokio::sync::Mutex::new(writer),
                pending,
                next_id: AtomicU64::new(1),
                events: Mutex::new(events_rx),
            }),
        })
    }

    /// QEMU's version.
    pub fn greeting(&self) -> &Greeting {
        &self.inner.greeting
    }

    /// Runs `command` with optional `arguments` and returns its `return` value.
    /// A QMP error reply becomes [`QmpError::Command`].
    pub async fn execute(&self, command: &str, arguments: Option<Value>) -> Result<Value> {
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        lock(&self.inner.pending)
            .as_mut()
            .ok_or(QmpError::Disconnected)?
            .insert(id, tx);
        let mut msg = json!({ "execute": command, "id": id });
        if let Some(args) = arguments {
            msg["arguments"] = args;
        }
        let sent = send(&mut *self.inner.writer.lock().await, &msg).await;
        if let Err(e) = sent {
            if let Some(p) = lock(&self.inner.pending).as_mut() {
                p.remove(&id);
            }
            return Err(e);
        }
        rx.await.map_err(|_| QmpError::Disconnected)?
    }

    /// A stream of the events QEMU sends from now on. It ends (`RecvError::Closed`)
    /// when the connection closes.
    pub fn events(&self) -> broadcast::Receiver<Event> {
        lock(&self.inner.events).resubscribe()
    }

    /// True once QEMU has closed the connection.
    pub fn is_closed(&self) -> bool {
        lock(&self.inner.pending).is_none()
    }
}

/// What `query-status` reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// The guest CPUs are running.
    pub running: bool,
    /// QEMU's run state, e.g. `running`, `paused`, `prelaunch`, `shutdown`, `guest-panicked`.
    pub status: String,
}

/// Typed wrappers for the commands Jellybean uses.
impl Qmp {
    pub async fn query_status(&self) -> Result<Status> {
        let v = self.execute("query-status", None).await?;
        Ok(Status {
            running: v.get("running").and_then(Value::as_bool).unwrap_or(false),
            status: v
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned(),
        })
    }

    /// Pauses the guest CPUs.
    pub async fn stop(&self) -> Result<()> {
        self.execute("stop", None).await.map(drop)
    }

    /// Resumes the guest CPUs.
    pub async fn cont(&self) -> Result<()> {
        self.execute("cont", None).await.map(drop)
    }

    /// Presses the virtual power button (ACPI); the guest decides what to do.
    pub async fn system_powerdown(&self) -> Result<()> {
        self.execute("system_powerdown", None).await.map(drop)
    }

    /// Hard reset, like the reset button.
    pub async fn system_reset(&self) -> Result<()> {
        self.execute("system_reset", None).await.map(drop)
    }

    /// Saves the guest screen as a PNG at `path` (written by QEMU, so absolute or relative
    /// to QEMU's working directory).
    pub async fn screendump_png(&self, path: &Path) -> Result<()> {
        let args = json!({ "filename": path.to_string_lossy(), "format": "png" });
        self.execute("screendump", Some(args)).await.map(drop)
    }

    /// Sets the VNC password (`-vnc …,password=on` refuses every client until then).
    /// VNC authentication only uses the first 8 characters.
    pub async fn set_vnc_password(&self, password: &str) -> Result<()> {
        let args = json!({ "protocol": "vnc", "password": password });
        self.execute("set_password", Some(args)).await.map(drop)
    }

    /// Removes the medium from the removable drive whose guest device has qdev id `device`
    /// (e.g. `dev-cd0`). `force` ejects even when the guest has locked the tray.
    pub async fn eject(&self, device: &str, force: bool) -> Result<()> {
        let args = json!({ "id": device, "force": force });
        self.execute("eject", Some(args)).await.map(drop)
    }

    /// Puts the image `filename` (a host path) in the removable drive whose guest device
    /// has qdev id `device`, read-only, replacing any medium. `format` is the block
    /// driver, e.g. `raw` for an ISO. QEMU opens the tray, swaps the medium and closes it.
    pub async fn change_medium(&self, device: &str, filename: &Path, format: &str) -> Result<()> {
        let args = json!({
            "id": device,
            "filename": filename.to_string_lossy(),
            "format": format,
            "read-only-mode": "read-only",
            "force": true,
        });
        self.execute("blockdev-change-medium", Some(args))
            .await
            .map(drop)
    }

    /// Makes QEMU exit at once. QEMU may close the socket before its reply arrives,
    /// which counts as success.
    pub async fn quit(&self) -> Result<()> {
        match self.execute("quit", None).await {
            Ok(_) | Err(QmpError::Disconnected) => Ok(()),
            Err(e) => Err(e),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

async fn send(writer: &mut OwnedWriteHalf, msg: &Value) -> Result<()> {
    let mut line = msg.to_string();
    line.push('\n');
    writer.write_all(line.as_bytes()).await?;
    Ok(())
}

/// Reads every message: events are broadcast, replies go to their waiting `execute`. When the socket
/// closes, every waiting call fails with [`QmpError::Disconnected`].
async fn read_loop(
    mut lines: Lines<BufReader<OwnedReadHalf>>,
    pending: Pending,
    events: broadcast::Sender<Event>,
) {
    while let Ok(Some(line)) = lines.next_line().await {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(event) = Event::parse(&msg) {
            let _ = events.send(event);
            continue;
        }
        let Some(id) = msg.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let waiter = lock(&pending).as_mut().and_then(|p| p.remove(&id));
        if let Some(tx) = waiter {
            let _ = tx.send(reply(msg));
        }
    }
    // Dropping the senders wakes every waiter with Disconnected.
    lock(&pending).take();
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

    /// A fake that answers capabilities, then hands over the connection.
    async fn ready<F, Fut>(dir: &Path, script: F) -> Qmp
    where
        F: FnOnce(Lines<BufReader<OwnedReadHalf>>, OwnedWriteHalf) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = ()> + Send,
    {
        let path = fake(dir, |mut lines, mut w| async move {
            expect(&mut lines).await;
            w.write_all(b"{\"return\": {}}\n").await.unwrap();
            script(lines, w).await;
        })
        .await;
        Qmp::connect(&path, CONNECT_TIMEOUT).await.unwrap()
    }

    #[tokio::test]
    async fn concurrent_calls_get_their_own_replies() {
        let tmp = tempfile::tempdir().unwrap();
        let qmp = ready(tmp.path(), |mut lines, mut w| async move {
            let a = expect(&mut lines).await;
            let b = expect(&mut lines).await;
            // Answer in reverse order, with an event in between.
            for cmd in [b, a] {
                let reply = json!({ "return": { "echo": cmd["execute"], "args": cmd["arguments"] }, "id": cmd["id"] });
                w.write_all(format!("{reply}\n{{\"event\": \"STOP\", \"timestamp\": {{}}}}\n").as_bytes())
                    .await
                    .unwrap();
            }
            let _ = lines.next_line().await;
        })
        .await;
        let (x, y) = tokio::join!(
            qmp.execute("query-status", None),
            qmp.execute(
                "human-monitor-command",
                Some(json!({ "command-line": "info" }))
            )
        );
        assert_eq!(x.unwrap()["echo"], "query-status");
        let y = y.unwrap();
        assert_eq!(y["echo"], "human-monitor-command");
        assert_eq!(y["args"]["command-line"], "info");
    }

    #[tokio::test]
    async fn errors_are_typed() {
        let tmp = tempfile::tempdir().unwrap();
        let qmp = ready(tmp.path(), |mut lines, mut w| async move {
            let cmd = expect(&mut lines).await;
            let reply = json!({ "error": { "class": "GenericError", "desc": "No such device" }, "id": cmd["id"] });
            w.write_all(format!("{reply}\n").as_bytes()).await.unwrap();
            let _ = lines.next_line().await;
        })
        .await;
        let err = qmp.execute("eject", None).await.unwrap_err();
        assert!(
            matches!(&err, QmpError::Command { class, desc } if class == "GenericError" && desc == "No such device"),
            "{err:?}"
        );
        assert_eq!(err.to_string(), "No such device");
    }

    #[tokio::test]
    async fn disconnect_fails_waiting_and_later_calls() {
        let tmp = tempfile::tempdir().unwrap();
        let qmp = ready(tmp.path(), |mut lines, w| async move {
            expect(&mut lines).await;
            drop(w);
            drop(lines);
        })
        .await;
        let err = qmp.execute("quit", None).await.unwrap_err();
        assert!(matches!(err, QmpError::Disconnected), "{err:?}");
        assert!(qmp.is_closed());
        assert!(matches!(
            qmp.execute("query-status", None).await,
            Err(QmpError::Disconnected)
        ));
    }

    #[tokio::test]
    async fn events_are_broadcast_until_disconnect() {
        let tmp = tempfile::tempdir().unwrap();
        let (go_tx, go_rx) = oneshot::channel::<()>();
        let qmp = ready(tmp.path(), |_lines, mut w| async move {
            go_rx.await.unwrap();
            w.write_all(
                b"{\"event\": \"STOP\", \"timestamp\": {\"seconds\": 2, \"microseconds\": 5}}\n\
                  {\"event\": \"SHUTDOWN\", \"data\": {\"guest\": true, \"reason\": \"guest-shutdown\"}, \"timestamp\": {\"seconds\": 3, \"microseconds\": 0}}\n",
            )
            .await
            .unwrap();
        })
        .await;
        let mut a = qmp.events();
        let mut b = qmp.events();
        go_tx.send(()).unwrap();
        let stop = a.recv().await.unwrap();
        assert_eq!(stop.name, "STOP");
        assert_eq!(stop.timestamp_us, 2_000_005);
        assert_eq!(stop.data, Value::Null);
        let shutdown = a.recv().await.unwrap();
        assert_eq!(shutdown.name, "SHUTDOWN");
        assert_eq!(shutdown.data["reason"], "guest-shutdown");
        assert_eq!(b.recv().await.unwrap().name, "STOP");
        assert!(matches!(
            a.recv().await,
            Err(broadcast::error::RecvError::Closed)
        ));
    }

    #[tokio::test]
    async fn typed_helpers_send_the_right_commands() {
        let tmp = tempfile::tempdir().unwrap();
        let (seen_tx, seen_rx) = oneshot::channel::<Vec<String>>();
        let qmp = ready(tmp.path(), |mut lines, mut w| async move {
            let mut seen = vec![];
            for _ in 0..6 {
                let cmd = expect(&mut lines).await;
                let name = cmd["execute"].as_str().unwrap().to_owned();
                if name == "quit" {
                    seen.push(name);
                    break; // close without replying, like QEMU may
                }
                let ret = if name == "query-status" {
                    json!({ "running": false, "status": "paused" })
                } else {
                    json!({})
                };
                let reply = json!({ "return": ret, "id": cmd["id"] });
                w.write_all(format!("{reply}\n").as_bytes()).await.unwrap();
                seen.push(name);
            }
            seen_tx.send(seen).unwrap();
        })
        .await;
        assert_eq!(
            qmp.query_status().await.unwrap(),
            Status {
                running: false,
                status: "paused".into()
            }
        );
        qmp.stop().await.unwrap();
        qmp.cont().await.unwrap();
        qmp.system_powerdown().await.unwrap();
        qmp.system_reset().await.unwrap();
        qmp.quit().await.unwrap();
        assert_eq!(
            seen_rx.await.unwrap(),
            [
                "query-status",
                "stop",
                "cont",
                "system_powerdown",
                "system_reset",
                "quit"
            ]
        );
    }

    #[tokio::test]
    async fn set_vnc_password_sends_protocol_and_password() {
        let tmp = tempfile::tempdir().unwrap();
        let (seen_tx, seen_rx) = oneshot::channel::<Value>();
        let qmp = ready(tmp.path(), |mut lines, mut w| async move {
            let cmd = expect(&mut lines).await;
            let reply = json!({ "return": {}, "id": cmd["id"] });
            w.write_all(format!("{reply}\n").as_bytes()).await.unwrap();
            seen_tx.send(cmd).unwrap();
        })
        .await;
        qmp.set_vnc_password("s3cret!x").await.unwrap();
        let cmd = seen_rx.await.unwrap();
        assert_eq!(cmd["execute"], "set_password");
        assert_eq!(cmd["execute"], "set_password");
        assert_eq!(
            cmd["arguments"],
            json!({ "protocol": "vnc", "password": "s3cret!x" })
        );
    }

    #[tokio::test]
    async fn media_commands_address_the_device_by_id() {
        let tmp = tempfile::tempdir().unwrap();
        let (seen_tx, seen_rx) = oneshot::channel::<Vec<Value>>();
        let qmp = ready(tmp.path(), |mut lines, mut w| async move {
            let mut seen = vec![];
            for _ in 0..2 {
                let cmd = expect(&mut lines).await;
                let reply = json!({ "return": {}, "id": cmd["id"] });
                w.write_all(format!("{reply}\n").as_bytes()).await.unwrap();
                seen.push(cmd);
            }
            seen_tx.send(seen).unwrap();
        })
        .await;
        qmp.eject("dev-cd0", true).await.unwrap();
        qmp.change_medium("dev-cd0", Path::new("/isos/a b.iso"), "raw")
            .await
            .unwrap();
        let seen = seen_rx.await.unwrap();
        assert_eq!(seen[0]["execute"], "eject");
        assert_eq!(
            seen[0]["arguments"],
            json!({ "id": "dev-cd0", "force": true })
        );
        assert_eq!(seen[1]["execute"], "blockdev-change-medium");
        assert_eq!(
            seen[1]["arguments"],
            json!({
                "id": "dev-cd0",
                "filename": "/isos/a b.iso",
                "format": "raw",
                "read-only-mode": "read-only",
                "force": true
            })
        );
    }

    #[tokio::test]
    async fn screendump_asks_for_png() {
        let tmp = tempfile::tempdir().unwrap();
        let (seen_tx, seen_rx) = oneshot::channel::<Value>();
        let qmp = ready(tmp.path(), |mut lines, mut w| async move {
            let cmd = expect(&mut lines).await;
            let reply = json!({ "return": {}, "id": cmd["id"] });
            w.write_all(format!("{reply}\n").as_bytes()).await.unwrap();
            seen_tx.send(cmd).unwrap();
        })
        .await;
        qmp.screendump_png(Path::new("/tmp/shot.png"))
            .await
            .unwrap();
        let cmd = seen_rx.await.unwrap();
        assert_eq!(cmd["execute"], "screendump");
        assert_eq!(
            cmd["arguments"],
            json!({ "filename": "/tmp/shot.png", "format": "png" })
        );
    }
}
