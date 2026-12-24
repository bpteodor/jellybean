//! The compatibility matrix (docs/compat.md): real installer ISOs, installed unattended
//! into VMs made from the wizard's presets and started by the supervisor, then booted
//! from their disk and checked over the serial console.
//!
//! Very slow, needs the ISOs and internet in the guest (packages), so ignored:
//!
//!   scripts/fetch-compat-images.sh
//!   cargo test --release -p jellybean-core --test compat -- --ignored --nocapture debian_arm64
//!
//! The VMs stay in `~/.cache/jellybean-test/compat-vms/` (an installed one is booted
//! again without reinstalling; delete its bundle to start over). Screenshots, the serial
//! log and timings of each run go to `~/.cache/jellybean-test/compat-results/<guest>/`.
//!
//! The installers are driven by typing on the VM's keyboard over QMP (`send-key`): at
//! the GRUB menu, `c` opens GRUB's command line, where the kernel is started with the
//! unattended-install options and the answers are served from a small HTTP server on
//! the Mac (the guest reaches it at 10.0.2.2 through user-mode networking).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use jellybean_core::config::{fit_to_firmware, preset, AccelPref, DriveKind, NetworkMode};
use jellybean_core::host::{HostInfo, SearchPaths};
use jellybean_core::library::{Bundle, HostLimits, NewDiskSpec, Tools};
use jellybean_core::qemu::{SERIAL_LOG, SERIAL_SOCKET};
use jellybean_core::runner::{LaunchSpec, SerialTail, Supervisor, VmState};
use jellybean_core::{Arch, Library, OsKind, QemuImg};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

/// Password of root and of the user `jelly` in every installed guest.
const PASSWORD: &str = "jellybean";
/// SHA-512 crypt of [`PASSWORD`] (`openssl passwd -6 -salt jellybean jellybean`).
const PASSWORD_HASH: &str =
    "$6$jellybean$iaKUXE/ZwF380tMbNE./D3hqa0aqctNSM2K5dNOtCp/2Xsx/zQ4oowKinX/4OrJAuD/ZWPaDwa6T859U4wgV..";

fn test_cache() -> PathBuf {
    std::env::var_os("JELLYBEAN_TEST_CACHE")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").expect("HOME is set"))
                .join(".cache/jellybean-test")
        })
}

fn iso(name: &str) -> PathBuf {
    let p = test_cache().join("compat").join(format!("{name}.iso"));
    assert!(
        p.exists(),
        "{} is missing: run scripts/fetch-compat-images.sh {name}",
        p.display()
    );
    p
}

/// The QEMU key names (qcodes) that type `c`, with shift when needed.
fn qcode(c: char) -> (bool, String) {
    let plain = |s: &str| (false, s.to_owned());
    let shift = |s: &str| (true, s.to_owned());
    match c {
        'a'..='z' | '0'..='9' => (false, c.to_string()),
        'A'..='Z' => (true, c.to_ascii_lowercase().to_string()),
        ' ' => plain("spc"),
        '\n' => plain("ret"),
        '\t' => plain("tab"),
        '/' => plain("slash"),
        '.' => plain("dot"),
        ',' => plain("comma"),
        ';' => plain("semicolon"),
        '=' => plain("equal"),
        '-' => plain("minus"),
        '\'' => plain("apostrophe"),
        '\\' => plain("backslash"),
        '[' => plain("bracket_left"),
        ']' => plain("bracket_right"),
        '`' => plain("grave_accent"),
        ':' => shift("semicolon"),
        '_' => shift("minus"),
        '"' => shift("apostrophe"),
        '+' => shift("equal"),
        '?' => shift("slash"),
        '>' => shift("dot"),
        '<' => shift("comma"),
        '|' => shift("backslash"),
        '{' => shift("bracket_left"),
        '}' => shift("bracket_right"),
        '~' => shift("grave_accent"),
        '!' => shift("1"),
        '@' => shift("2"),
        '#' => shift("3"),
        '$' => shift("4"),
        '%' => shift("5"),
        '^' => shift("6"),
        '&' => shift("7"),
        '*' => shift("8"),
        '(' => shift("9"),
        ')' => shift("0"),
        other => panic!("no key for {other:?}"),
    }
}

/// Serves `files` (path → body) over HTTP on 127.0.0.1; returns the port.
async fn serve(files: HashMap<String, String>) -> u16 {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    let files = Arc::new(files);
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = listener.accept().await else {
                return;
            };
            let files = files.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 8192];
                let mut n = 0;
                while n < buf.len() {
                    match s.read(&mut buf[n..]).await {
                        Ok(0) | Err(_) => break,
                        Ok(k) => n += k,
                    }
                    if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let path = path.split('?').next().unwrap_or("/");
                eprintln!("[http] GET {path}");
                let (status, body) = match files.get(path) {
                    Some(b) => ("200 OK", b.clone()),
                    None => ("404 Not Found", String::new()),
                };
                let head = format!(
                    "HTTP/1.0 {status}\r\nContent-Length: {}\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(body.as_bytes()).await;
            });
        }
    });
    port
}

/// One guest of the matrix being driven.
struct Run {
    name: String,
    sup: Supervisor,
    lib: Library,
    spec: LaunchSpec,
    id: Uuid,
    results: PathBuf,
    begun: Instant,
    shots: u32,
    tail: Option<SerialTail>,
    serial: String,
    pos: usize,
    log: String,
}

impl Run {
    /// The guest's VM from the preset for `arch`/`os` with `iso` in its CD drive, made
    /// once and then reused.
    fn new(name: &str, arch: Arch, os: OsKind, accel: AccelPref, iso: &Path, disk_gib: u32) -> Run {
        let cache = test_cache();
        let results = cache.join("compat-results").join(name);
        std::fs::create_dir_all(&results).unwrap();
        let host = HostInfo::detect(&SearchPaths::from_env(None, None), &cache);
        let spec = LaunchSpec::from_host(&host, arch).expect("QEMU for the guest");
        let lib = Library::open(cache.join("compat-vms")).unwrap();
        let limits = limits();
        let existing = lib
            .list()
            .unwrap()
            .into_iter()
            .filter_map(|e| e.config)
            .find(|c| c.name == name);
        let id = match existing {
            Some(c) => c.id,
            None => {
                let mut config = preset(arch, os);
                fit_to_firmware(&mut config, &host.firmware);
                config.name = name.to_owned();
                config.system.accel_pref = accel;
                config.system.cores = 4;
                config.networks[0].mode = NetworkMode::User;
                for d in config.drives.iter_mut() {
                    if d.kind == DriveKind::Cdrom {
                        d.path = Some(iso.to_path_buf());
                    }
                }
                let tools = Tools {
                    qemu_img: host.binaries.img.clone().map(QemuImg::new),
                    firmware: host.firmware.clone(),
                };
                let e = lib
                    .create_vm(
                        &config,
                        Some(NewDiskSpec { size_gib: disk_gib }),
                        &tools,
                        limits,
                    )
                    .unwrap();
                e.config.unwrap().id
            }
        };
        Run {
            name: name.to_owned(),
            sup: Supervisor::new(),
            lib,
            spec,
            id,
            results,
            begun: Instant::now(),
            shots: 0,
            tail: None,
            serial: String::new(),
            pos: 0,
            log: String::new(),
        }
    }

    fn bundle(&self) -> Bundle {
        self.lib.find(self.id).unwrap()
    }

    /// The install finished earlier (marker file in the bundle).
    fn installed(&self) -> bool {
        self.bundle().dir.join("compat-installed").exists()
    }

    fn mark_installed(&mut self) {
        std::fs::write(self.bundle().dir.join("compat-installed"), "").unwrap();
        // Boot from the disk from now on: empty the CD drives.
        let mut c = self.bundle().config;
        for d in c.drives.iter_mut().filter(|d| d.kind == DriveKind::Cdrom) {
            d.path = None;
        }
        self.lib.update_vm(&c, limits()).unwrap();
    }

    fn note(&mut self, msg: &str) {
        let line = format!("[{:>6.0}s] {msg}", self.begun.elapsed().as_secs_f64());
        eprintln!("{} {line}", self.name);
        self.log.push_str(&line);
        self.log.push('\n');
        let _ = std::fs::write(self.results.join("timeline.txt"), &self.log);
    }

    fn start(&mut self) {
        let b = self.bundle();
        let started = self.sup.start(&b, &self.spec).unwrap();
        self.tail = Some(SerialTail::new(b.dir.join(SERIAL_LOG)));
        self.serial.clear();
        self.pos = 0;
        let msg = format!(
            "started ({:?}); log {}",
            started.accel.accel,
            started.log.display()
        );
        self.note(&msg);
    }

    async fn wait_running(&self) {
        for _ in 0..400 {
            if self.sup.state(self.id) == VmState::Running {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{} never ran: {:?}", self.name, self.sup.state(self.id));
    }

    async fn shot(&mut self, label: &str) {
        self.shots += 1;
        let path = self.results.join(format!("{:03}-{label}.png", self.shots));
        if let Err(e) = self.sup.screenshot(self.id, &path).await {
            eprintln!("screenshot failed: {e}");
        }
    }

    fn read_serial(&mut self) {
        if let Some(t) = self.tail.as_mut() {
            if let Some(c) = t.read_new().unwrap() {
                self.serial.push_str(&c.text);
            }
        }
        let _ = std::fs::write(self.results.join("serial.log"), &self.serial);
    }

    /// Waits for `marker` on the serial console after what was consumed so far,
    /// screenshotting every `shot_every` (when given).
    async fn wait_serial(&mut self, marker: &str, timeout: Duration, shot_every: Option<Duration>) {
        let from = self.pos;
        let begun = Instant::now();
        let mut next_shot = Instant::now();
        loop {
            self.read_serial();
            if let Some(i) = self.serial[from..].find(marker) {
                self.pos = from + i + marker.len();
                return;
            }
            let state = self.sup.state(self.id);
            assert!(
                state.is_active(),
                "{}: QEMU ended ({state:?}) waiting for {marker:?}",
                self.name
            );
            if let Some(every) = shot_every {
                if Instant::now() >= next_shot {
                    self.shot("progress").await;
                    next_shot = Instant::now() + every;
                }
            }
            if begun.elapsed() > timeout {
                self.shot("timeout").await;
                panic!("{}: no {marker:?} after {timeout:?}", self.name);
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    /// Waits until QEMU exits (the installer powers off), screenshotting now and then.
    async fn wait_exit(&mut self, timeout: Duration, shot_every: Duration) {
        let begun = Instant::now();
        let mut next_shot = Instant::now() + shot_every;
        loop {
            self.read_serial();
            if !self.sup.state(self.id).is_active() {
                let state = self.sup.state(self.id);
                self.note(&format!("QEMU exited: {state:?}"));
                assert_eq!(state, VmState::Stopped, "{}: {state:?}", self.name);
                return;
            }
            if Instant::now() >= next_shot {
                self.shot("install").await;
                next_shot = Instant::now() + shot_every;
            }
            if begun.elapsed() > timeout {
                self.shot("timeout").await;
                panic!("{}: still running after {timeout:?}", self.name);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }

    /// Presses keys at once (a chord), e.g. `["ctrl", "x"]`.
    async fn chord(&self, keys: &[&str]) {
        let keys: Vec<_> = keys
            .iter()
            .map(|k| json!({"type": "qcode", "data": k}))
            .collect();
        self.sup
            .qmp(self.id)
            .expect("QMP is up")
            .execute("send-key", Some(json!({ "keys": keys })))
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(40)).await;
    }

    /// Types `text` on the guest's keyboard.
    async fn type_text(&self, text: &str) {
        for c in text.chars() {
            let (shift, key) = qcode(c);
            if shift {
                self.chord(&["shift", &key]).await;
            } else {
                self.chord(&[&key]).await;
            }
        }
    }

    /// Types `line` + Enter on the serial console.
    async fn serial_line(&self, line: &str) {
        self.serial_raw(&format!("{line}\n")).await;
    }

    /// Sends `text` as is to the serial console.
    async fn serial_raw(&self, text: &str) {
        let path = self.bundle().dir.join(SERIAL_SOCKET);
        let s = tokio::net::UnixStream::connect(&path).await.unwrap();
        let (mut r, mut w) = s.into_split();
        // QEMU's echo goes to the log too: drain the socket.
        tokio::spawn(async move {
            let mut buf = [0u8; 4096];
            while matches!(r.read(&mut buf).await, Ok(n) if n > 0) {}
        });
        w.write_all(text.as_bytes()).await.unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    /// Logs in as root on the serial console and runs `cmd`; returns its output.
    async fn login_and_run(&mut self, prompt_timeout: Duration, cmd: &str) -> String {
        self.wait_serial("login:", prompt_timeout, Some(Duration::from_secs(20)))
            .await;
        self.note("login prompt on the serial console");
        self.shot("login").await;
        // Persistent socket for the whole session: open once.
        let path = self.bundle().dir.join(SERIAL_SOCKET);
        let s = tokio::net::UnixStream::connect(&path).await.unwrap();
        let (mut r, mut w) = s.into_split();
        tokio::spawn(async move {
            let mut buf = [0u8; 4096];
            while matches!(r.read(&mut buf).await, Ok(n) if n > 0) {}
        });
        w.write_all(b"root\n").await.unwrap();
        self.wait_serial("assword:", Duration::from_secs(30), None)
            .await;
        w.write_all(format!("{PASSWORD}\n").as_bytes())
            .await
            .unwrap();
        // Emulated guests still busy booting a desktop take a while to give a shell.
        self.wait_serial("root@", Duration::from_secs(300), None)
            .await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        w.write_all(format!("{cmd}; echo @@done@@\n").as_bytes())
            .await
            .unwrap();
        self.wait_serial("echo @@done@@", Duration::from_secs(120), None)
            .await;
        let from = self.pos;
        self.wait_serial("@@done@@", Duration::from_secs(300), None)
            .await;
        let out = self.serial[from..self.pos - "@@done@@".len()].to_owned();
        self.note(&format!("ran {cmd:?}:\n{out}"));
        self.shot("logged-in").await;
        w.write_all(b"poweroff\n").await.unwrap();
        out
    }
}

fn limits() -> HostLimits {
    HostLimits {
        cpus: 64,
        memory_mib: 1 << 20,
    }
}

/// Debian netinst answers: everything automatic, standard system + SSH, powers off.
fn debian_preseed(console: &str) -> String {
    format!(
        "\
d-i debian-installer/locale string en_US.UTF-8
d-i keyboard-configuration/xkb-keymap select us
d-i netcfg/choose_interface select auto
d-i netcfg/get_hostname string jellybean
d-i netcfg/get_domain string local
d-i hw-detect/load_firmware boolean false
d-i mirror/country string manual
d-i mirror/http/hostname string deb.debian.org
d-i mirror/http/directory string /debian
d-i mirror/http/proxy string
d-i passwd/root-password password {PASSWORD}
d-i passwd/root-password-again password {PASSWORD}
d-i passwd/user-fullname string Jelly
d-i passwd/username string jelly
d-i passwd/user-password password {PASSWORD}
d-i passwd/user-password-again password {PASSWORD}
d-i clock-setup/utc boolean true
d-i time/zone string UTC
d-i clock-setup/ntp boolean false
d-i partman-auto/disk string /dev/vda
d-i partman-auto/method string regular
d-i partman-auto/choose_recipe select atomic
d-i partman-partitioning/confirm_write_new_label boolean true
d-i partman/choose_partition select finish
d-i partman/confirm boolean true
d-i partman/confirm_nooverwrite boolean true
d-i partman-efi/non_efi_system boolean true
d-i apt-setup/cdrom/set-first boolean false
d-i apt-setup/non-free-firmware boolean true
tasksel tasksel/first multiselect standard, ssh-server
d-i pkgsel/upgrade select none
popularity-contest popularity-contest/participate boolean false
d-i grub-installer/only_debian boolean true
d-i grub-installer/bootdev string /dev/vda
d-i grub-installer/force-efi-extra-removable boolean true
d-i debian-installer/add-kernel-opts string console={console}
d-i finish-install/reboot_in_progress note
d-i debian-installer/exit/poweroff boolean true
"
    )
}

/// Ubuntu autoinstall answers (cloud-init NoCloud): direct disk layout, SSH, powers off.
fn ubuntu_user_data(console: &str) -> String {
    format!(
        "\
#cloud-config
autoinstall:
  version: 1
  interactive-sections: []
  refresh-installer:
    update: false
  locale: en_US.UTF-8
  keyboard:
    layout: us
  identity:
    hostname: jellybean
    username: jelly
    password: '{PASSWORD_HASH}'
  ssh:
    install-server: true
  storage:
    layout:
      name: direct
  updates: security
  late-commands:
    - curtin in-target -- sed -i 's/^GRUB_CMDLINE_LINUX_DEFAULT=.*/GRUB_CMDLINE_LINUX_DEFAULT=\"console=tty0 console={console}\"/' /etc/default/grub
    - curtin in-target -- update-grub
    - curtin in-target -- passwd -u root
    - curtin in-target -- usermod -p '{PASSWORD_HASH}' root
  shutdown: poweroff
"
    )
}

/// How long the firmware and GRUB may take to show the menu (emulated x86 is slow).
fn menu_wait(arch: Arch) -> Duration {
    match arch {
        Arch::Aarch64 => Duration::from_secs(60),
        Arch::X86_64 => Duration::from_secs(90),
    }
}

/// Opens GRUB's command line and boots `kernel`/`initrd` with `cmdline`.
async fn grub_boot(run: &mut Run, menu_wait: Duration, kernel: &str, initrd: &str, cmdline: &str) {
    run.wait_running().await;
    // On ARM, GRUB's menu also goes to the serial port; x86's graphical menu does not,
    // so after `menu_wait` go on anyway (Debian and Ubuntu menus wait without a timeout).
    // Up arrows stop a menu countdown (Ubuntu Desktop boots its live system after
    // 30 s) and do nothing in the firmware before it.
    let begun = Instant::now();
    loop {
        run.read_serial();
        if run.serial[run.pos..].contains("GNU GRUB") || begun.elapsed() > menu_wait {
            break;
        }
        run.chord(&["up"]).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    tokio::time::sleep(Duration::from_secs(3)).await;
    run.shot("grub").await;
    run.type_text("c").await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    run.type_text(&format!("linux {kernel} {cmdline}\n")).await;
    run.type_text(&format!("initrd {initrd}\n")).await;
    run.shot("grub-cmdline").await;
    run.note("typed the GRUB commands");
    run.type_text("boot\n").await;
}

async fn debian(name: &str, arch: Arch, accel: AccelPref, install_timeout: Duration) {
    let (iso_name, dir, console) = match arch {
        Arch::Aarch64 => ("debian-arm64", "install.a64", "ttyAMA0"),
        Arch::X86_64 => ("debian-amd64", "install.amd", "ttyS0"),
    };
    let mut run = Run::new(name, arch, OsKind::Linux, accel, &iso(iso_name), 16);
    if !run.installed() {
        let port = serve(HashMap::from([(
            "/preseed.cfg".to_owned(),
            debian_preseed(console),
        )]))
        .await;
        run.start();
        grub_boot(
            &mut run,
            menu_wait(arch),
            &format!("/{dir}/vmlinuz"),
            &format!("/{dir}/initrd.gz"),
            &format!(
                "auto=true priority=critical preseed/url=http://10.0.2.2:{port}/preseed.cfg \
                 hostname=jellybean domain=local locale=en_US.UTF-8 keymap=us console={console} ---"
            ),
        )
        .await;
        run.wait_exit(install_timeout, Duration::from_secs(60))
            .await;
        run.note("installed");
        run.mark_installed();
    }
    run.start();
    run.wait_running().await;
    let out = run
        .login_and_run(
            Duration::from_secs(600),
            "sleep 8; uname -m; . /etc/os-release; echo $PRETTY_NAME; ip -br a | grep -v lo",
        )
        .await;
    assert!(out.contains("Debian"), "{out}");
    assert!(out.contains("10.0.2.15/24"), "no IPv4 address: {out}");
    run.wait_exit(Duration::from_secs(120), Duration::from_secs(30))
        .await;
}

async fn ubuntu(
    name: &str,
    arch: Arch,
    iso_name: &str,
    accel: AccelPref,
    memory_mib: u32,
    install_timeout: Duration,
) {
    let console = match arch {
        Arch::Aarch64 => "ttyAMA0",
        Arch::X86_64 => "ttyS0",
    };
    let mut run = Run::new(name, arch, OsKind::Linux, accel, &iso(iso_name), 32);
    let mut c = run.bundle().config;
    c.system.memory_mib = memory_mib;
    run.lib.update_vm(&c, limits()).unwrap();
    if !run.installed() {
        let port = serve(HashMap::from([
            ("/user-data".to_owned(), ubuntu_user_data(console)),
            (
                "/meta-data".to_owned(),
                "instance-id: jellybean\n".to_owned(),
            ),
            ("/vendor-data".to_owned(), String::new()),
        ]))
        .await;
        run.start();
        grub_boot(
            &mut run,
            menu_wait(arch),
            "/casper/vmlinuz",
            "/casper/initrd",
            &format!(
                "autoinstall \"ds=nocloud;s=http://10.0.2.2:{port}/\" console=tty0 console={console} ---"
            ),
        )
        .await;
        run.wait_exit(install_timeout, Duration::from_secs(60))
            .await;
        run.note("installed");
        run.mark_installed();
    }
    run.start();
    run.wait_running().await;
    let out = run
        .login_and_run(
            Duration::from_secs(900),
            // A desktop also waits for its login screen (the display manager).
            if name.contains("desktop") {
                "sleep 8; uname -m; . /etc/os-release; echo $PRETTY_NAME; ip -br a | grep -v lo; \
                 until systemctl is-active -q gdm; do sleep 5; done; sleep 30; \
                 echo dm=$(systemctl is-active gdm)"
            } else {
                "sleep 8; uname -m; . /etc/os-release; echo $PRETTY_NAME; ip -br a | grep -v lo"
            },
        )
        .await;
    assert!(out.contains("Ubuntu"), "{out}");
    if name.contains("desktop") {
        assert!(out.contains("dm=active"), "no login screen: {out}");
    }
    assert!(out.contains("10.0.2.15/24"), "no IPv4 address: {out}");
    run.wait_exit(Duration::from_secs(180), Duration::from_secs(30))
        .await;
}

#[tokio::test]
#[ignore = "installs Debian from the netinst ISO: run scripts/fetch-compat-images.sh"]
async fn debian_arm64() {
    debian(
        "debian-arm64",
        Arch::Aarch64,
        AccelPref::Auto,
        Duration::from_secs(40 * 60),
    )
    .await;
}

#[tokio::test]
#[ignore = "installs Debian from the netinst ISO under TCG (an hour or more)"]
async fn debian_amd64() {
    debian(
        "debian-amd64",
        Arch::X86_64,
        AccelPref::Tcg,
        Duration::from_secs(150 * 60),
    )
    .await;
}

#[tokio::test]
#[ignore = "installs Ubuntu Server: run scripts/fetch-compat-images.sh"]
async fn ubuntu_server_arm64() {
    ubuntu(
        "ubuntu-server-arm64",
        Arch::Aarch64,
        "ubuntu-server-arm64",
        AccelPref::Auto,
        2048,
        Duration::from_secs(60 * 60),
    )
    .await;
}

#[tokio::test]
#[ignore = "installs Ubuntu Desktop under TCG (hours)"]
async fn ubuntu_desktop_amd64() {
    ubuntu(
        "ubuntu-desktop-amd64",
        Arch::X86_64,
        "ubuntu-desktop-amd64",
        AccelPref::Tcg,
        6144,
        Duration::from_secs(240 * 60),
    )
    .await;
}

/// Drives a guest by hand: boots it, then follows commands appended to
/// `compat-results/<guest>/cmd.txt`, one per line, answering in `acks.txt`:
///
/// - `key <qcode> [<qcode>…]`: press keys together, e.g. `key ret`, `key ctrl alt delete`
/// - `type <text>`: type text on the keyboard (`\n` for Enter)
/// - `serial <text>`: type a line on the serial console
/// - `serialraw <text>`: send text as is (`\e` escape, `\n`, `\r`)
/// - `shot <label>`: screenshot
/// - `wait <seconds>`
/// - `start` / `kill`: start the VM / force it off
/// - `installed`: mark the install done (empties the CD drives)
/// - `quit`
///
/// The guest is picked with `JELLYBEAN_COMPAT_GUEST`: `freedos`, `freebsd-arm64`.
#[tokio::test]
#[ignore = "interactive: drive a guest with commands in compat-results/<guest>/cmd.txt"]
async fn drive() {
    let guest = std::env::var("JELLYBEAN_COMPAT_GUEST").expect("JELLYBEAN_COMPAT_GUEST");
    let mut run = match guest.as_str() {
        "freedos" => {
            let run = Run::new(
                &guest,
                Arch::X86_64,
                OsKind::Other,
                AccelPref::Tcg,
                &iso("freedos"),
                2,
            );
            // A BIOS-only guest: the wizard's firmware choice.
            let mut c = run.bundle().config;
            c.system.firmware = jellybean_core::config::Firmware::Bios;
            // DOS has no AHCI driver (its CD driver halts on q35): the older `pc`
            // machine with IDE drives.
            c.system.machine = "pc".into();
            c.system.cpu_model = "host".into();
            for d in c.drives.iter_mut() {
                d.interface = jellybean_core::config::DriveInterface::Ide;
            }
            c.system.cores = 1;
            c.system.memory_mib = 256;
            run.lib.update_vm(&c, limits()).unwrap();
            run
        }
        "freebsd-arm64" => Run::new(
            &guest,
            Arch::Aarch64,
            OsKind::Other,
            AccelPref::Auto,
            &iso("freebsd-arm64"),
            16,
        ),
        other => panic!("unknown guest {other}"),
    };
    let cmds = run.results.join("cmd.txt");
    let acks = run.results.join("acks.txt");
    std::fs::write(&cmds, "").unwrap();
    std::fs::write(&acks, "").unwrap();
    let mut done = 0;
    loop {
        run.read_serial();
        let text = std::fs::read_to_string(&cmds).unwrap_or_default();
        let lines: Vec<String> = text.lines().map(str::to_owned).collect();
        if done >= lines.len() {
            tokio::time::sleep(Duration::from_millis(300)).await;
            continue;
        }
        let line = lines[done].clone();
        done += 1;
        let (cmd, arg) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        match cmd {
            "key" => run.chord(&arg.split_whitespace().collect::<Vec<_>>()).await,
            "type" => run.type_text(&arg.replace("\\n", "\n")).await,
            "serial" => run.serial_line(arg).await,
            "serialraw" => {
                run.serial_raw(
                    &arg.replace("\\e", "\x1b")
                        .replace("\\n", "\n")
                        .replace("\\r", "\r"),
                )
                .await
            }
            "shot" => run.shot(arg).await,
            "wait" => tokio::time::sleep(Duration::from_secs_f64(arg.parse().unwrap())).await,
            "start" => {
                run.start();
                run.wait_running().await;
            }
            "kill" => run.sup.kill(run.id).await.unwrap(),
            "installed" => run.mark_installed(),
            "quit" => {
                let _ = run.sup.kill(run.id).await;
                break;
            }
            other => eprintln!("unknown command {other}"),
        }
        let state = run.sup.state(run.id);
        run.note(&format!("{line} → {state:?}"));
        let ack = format!("{done} {line} → {state:?}\n");
        let mut a = std::fs::read_to_string(&acks).unwrap_or_default();
        a.push_str(&ack);
        std::fs::write(&acks, a).unwrap();
    }
}
