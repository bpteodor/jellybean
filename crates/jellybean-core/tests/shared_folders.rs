//! M6.3.3: shared folders (virtio-9p) work in real Linux guests. Boots the Alpine "virt"
//! live ISO with a writable and a read-only share, logs in on the serial port, mounts both
//! with the commands Settings → Sharing shows, and checks reads, writes and the read-only
//! refusal from both sides. It also checks a port forward end to end: a TCP connection to
//! the forwarded port on the Mac reaches a listener in the guest. Slow and needs the ISOs,
//! so ignored by default:
//!
//!   scripts/fetch-test-images.sh
//!   cargo test -p jellybean-core --test shared_folders -- --ignored --nocapture

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jellybean_core::config::{
    preset, AccelPref, DriveKind, NetworkMode, PortForward, Protocol, SharedDir,
};
use jellybean_core::host::{HostInfo, SearchPaths};
use jellybean_core::library::{HostLimits, Tools};
use jellybean_core::qemu::{SERIAL_LOG, SERIAL_SOCKET};
use jellybean_core::runner::{lock, LaunchSpec, SerialTail, Supervisor};
use jellybean_core::{Arch, Library, OsKind, QemuImg};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The mount options of `ui/src/mount9p.ts` (the line the Sharing tab offers to copy).
const OPTIONS: &str = "trans=virtio,version=9p2000.L,msize=524288";

fn cache_dir() -> PathBuf {
    std::env::var_os("JELLYBEAN_TEST_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME is set"))
                .join(".cache/jellybean-test")
        })
}

struct KillOnDrop(u32);
impl Drop for KillOnDrop {
    fn drop(&mut self) {
        lock::kill_qemu(self.0);
    }
}

/// The serial console of a booted guest.
struct Console {
    tail: SerialTail,
    out: String,
    /// How far `out` has been consumed by [`Console::wait_for`].
    pos: usize,
    /// Where we type. What QEMU sends back is drained (and read from the log instead):
    /// unread output would fill the socket and stall the guest.
    sock: tokio::net::unix::OwnedWriteHalf,
}

impl Console {
    /// Reads serial output until `marker` appears after what was consumed so far, and
    /// returns the text before it (consuming the marker).
    async fn wait_for(&mut self, marker: &str, timeout: Duration) -> String {
        let from = self.pos;
        let begun = Instant::now();
        loop {
            if let Some(c) = self.tail.read_new().unwrap() {
                self.out.push_str(&c.text);
            }
            if let Some(i) = self.out[from..].find(marker) {
                self.pos = from + i + marker.len();
                return self.out[from..from + i].to_owned();
            }
            assert!(
                begun.elapsed() < timeout,
                "no {marker:?} after {timeout:?}; serial output:\n{}",
                &self.out[from..]
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Types `line` and returns what it printed up to the `@@done <n>@@` marker.
    async fn run(&mut self, n: u32, line: &str) -> String {
        let cmd = format!("{line}; echo @@done {n}@@\n");
        self.sock.write_all(cmd.as_bytes()).await.unwrap();
        // The echo of the typed line contains the marker too: skip past it first.
        self.wait_for(&format!("echo @@done {n}@@"), Duration::from_secs(30))
            .await;
        self.wait_for(&format!("@@done {n}@@"), Duration::from_secs(60))
            .await
    }
}

async fn shares_work(arch: Arch, accel: AccelPref, boot_timeout: Duration) {
    let name = match arch {
        Arch::X86_64 => "x86_64",
        Arch::Aarch64 => "aarch64",
    };
    let iso = cache_dir().join(format!("alpine-virt-{name}.iso"));
    assert!(
        iso.exists(),
        "{} is missing: run scripts/fetch-test-images.sh",
        iso.display()
    );
    let tmp = tempfile::tempdir().unwrap();
    let rw = tmp.path().join("rw");
    let ro = tmp.path().join("ro");
    std::fs::create_dir_all(&rw).unwrap();
    std::fs::create_dir_all(&ro).unwrap();
    std::fs::write(rw.join("from-mac.txt"), "hello from the Mac\n").unwrap();
    std::fs::write(ro.join("readme.txt"), "read only\n").unwrap();

    let host = HostInfo::detect(&SearchPaths::from_env(None, None), tmp.path());
    let spec = LaunchSpec::from_host(&host, arch).expect("QEMU for the guest is installed");
    let tools = Tools {
        qemu_img: Some(QemuImg::new(host.binaries.img.clone().expect("qemu-img"))),
        firmware: host.firmware.clone(),
    };
    let limits = HostLimits {
        cpus: 64,
        memory_mib: 1 << 20,
    };
    let lib = Library::open(tmp.path().join("VMs")).unwrap();
    let mut config = preset(arch, OsKind::Linux);
    // Short: the serial socket path must fit a unix socket address (~104 bytes).
    config.name = format!("9p {name}");
    config.system.memory_mib = 1024;
    config.system.accel_pref = accel;
    let host_port = {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        l.local_addr().unwrap().port()
    };
    config.networks[0].mode = NetworkMode::User;
    config.networks[0].port_forwards = vec![PortForward {
        protocol: Protocol::Tcp,
        host_port,
        guest_port: 7777,
    }];
    config.display.vnc = false;
    config.drives.retain(|d| d.kind == DriveKind::Cdrom);
    config.drives[0].path = Some(iso);
    config.shared_dirs = vec![
        SharedDir {
            host_path: rw.clone(),
            tag: "rw".into(),
            read_only: false,
        },
        SharedDir {
            host_path: ro.clone(),
            tag: "ro".into(),
            read_only: true,
        },
    ];
    let entry = lib.create_vm(&config, None, &tools, limits).unwrap();
    let bundle = lib.find(entry.config.unwrap().id).unwrap();

    let sup = Supervisor::new();
    let started = sup.start(&bundle, &spec).unwrap();
    let _guard = KillOnDrop(started.pid);
    let mut con = Console {
        tail: SerialTail::new(bundle.dir.join(SERIAL_LOG)),
        out: String::new(),
        pos: 0,
        sock: connect(&bundle.dir.join(SERIAL_SOCKET)).await,
    };
    con.wait_for("login:", boot_timeout).await;
    con.sock.write_all(b"root\n").await.unwrap();
    con.wait_for("Welcome to Alpine", Duration::from_secs(30))
        .await;

    let mut n = 0;
    let mut run = async |line: String| {
        n += 1;
        let out = con.run(n, &line).await;
        eprintln!("$ {line}\n{out}");
        out
    };
    for tag in ["rw", "ro"] {
        let ro_opt = if tag == "ro" { ",ro" } else { "" };
        let out = run(format!(
            "mkdir -p /mnt/{tag} && mount -t 9p -o {OPTIONS}{ro_opt} {tag} /mnt/{tag} && echo mounted-{tag}"
        ))
        .await;
        assert!(out.contains(&format!("mounted-{tag}\r")), "{out}");
    }
    // Mac → guest.
    let out = run("cat /mnt/rw/from-mac.txt /mnt/ro/readme.txt".into()).await;
    assert!(out.contains("hello from the Mac"), "{out}");
    assert!(out.contains("read only"), "{out}");
    // Guest → Mac, with an owner and mode the Mac user can't set (mapped-xattr).
    let out = run(
        "echo written in the guest > /mnt/rw/from-guest.txt && chown 1234:1234 /mnt/rw/from-guest.txt \
         && chmod 640 /mnt/rw/from-guest.txt && mkdir /mnt/rw/dir && stat -c '%u:%g %a' /mnt/rw/from-guest.txt"
            .into(),
    )
    .await;
    assert!(out.contains("1234:1234 640"), "{out}");
    // The read-only share refuses writes.
    let out = run("touch /mnt/ro/nope 2>&1; echo status=$?".into()).await;
    assert!(out.contains("Read-only file system"), "{out}");
    assert!(out.contains("status=1"), "{out}");
    // Even mounted without `ro`, QEMU itself refuses writes to the read-only share.
    // (A tag mounts once at a time: unmount the read-only mount first.)
    let out = run(format!(
        "umount /mnt/ro && mount -t 9p -o {OPTIONS} ro /mnt/ro && echo again"
    ))
    .await;
    assert!(out.contains("again\r"), "{out}");
    let out = run("touch /mnt/ro/nope 2>&1; echo status=$?".into()).await;
    assert!(out.contains("status=1"), "{out}");
    assert!(out.contains("Read-only file system"), "{out}");
    run("sync".into()).await;

    // Port forward: Mac 127.0.0.1:<host_port> → guest :7777 (user-mode network, 10.0.2.15).
    // (Short lines: the guest's terminal wraps long ones, splitting the marker.)
    run("ip link set eth0 up".into()).await;
    run("ip addr add 10.0.2.15/24 dev eth0".into()).await;
    run("echo pong-from-guest >/tmp/p".into()).await;
    run("(nc -lp 7777 </tmp/p >/tmp/got &)".into()).await;
    let out = run("sleep 1; echo listening".into()).await;
    assert!(out.contains("listening\r"), "{out}");
    let mut tcp = tokio::net::TcpStream::connect(("127.0.0.1", host_port))
        .await
        .unwrap();
    tcp.write_all(b"ping-from-mac\n").await.unwrap();
    let mut reply = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(10), async {
        let mut buf = [0u8; 256];
        while let Ok(n) = tcp.read(&mut buf).await {
            if n == 0 {
                break;
            }
            reply.extend_from_slice(&buf[..n]);
            if String::from_utf8_lossy(&reply).contains("pong-from-guest") {
                break;
            }
        }
    })
    .await;
    assert!(
        String::from_utf8_lossy(&reply).contains("pong-from-guest"),
        "{:?}",
        String::from_utf8_lossy(&reply)
    );
    drop(tcp);
    let out = run("sleep 1; cat /tmp/got".into()).await;
    assert!(out.contains("ping-from-mac"), "{out}");

    assert_eq!(
        std::fs::read_to_string(rw.join("from-guest.txt")).unwrap(),
        "written in the guest\n"
    );
    assert!(rw.join("dir").is_dir());
    assert!(!ro.join("nope").exists());
    sup.kill(bundle.config.id).await.unwrap();
}

async fn connect(path: &Path) -> tokio::net::unix::OwnedWriteHalf {
    for _ in 0..100 {
        if let Ok(s) = tokio::net::UnixStream::connect(path).await {
            let (mut read, write) = s.into_split();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                while matches!(read.read(&mut buf).await, Ok(n) if n > 0) {}
            });
            return write;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("no serial socket at {}", path.display());
}

#[tokio::test]
#[ignore = "boots a real ISO: run scripts/fetch-test-images.sh, then use --ignored"]
async fn shared_folders_work_in_arm_linux() {
    shares_work(Arch::Aarch64, AccelPref::Auto, Duration::from_secs(120)).await;
}

#[tokio::test]
#[ignore = "boots a real ISO: run scripts/fetch-test-images.sh, then use --ignored"]
async fn shared_folders_work_in_x86_linux() {
    shares_work(Arch::X86_64, AccelPref::Tcg, Duration::from_secs(300)).await;
}
