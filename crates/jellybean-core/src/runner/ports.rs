//! Loopback ports for a VM's screen (QEMU's VNC server and its WebSocket), and the
//! check that a VM's port forwards can listen before it starts.
//!
//! Ports are chosen when the VM starts and kept as runtime state: in the supervisor
//! and in `run/console.json` (so a VM adopted by a later session of the app can be
//! reached again). They never go into `vm.toml`.

use std::collections::BTreeMap;
use std::net::{Ipv4Addr, TcpListener, UdpSocket};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::config::{NetworkConfig, NetworkMode, PortForward, Protocol};
use crate::{Error, Result};

/// The ports file, relative to the bundle.
pub const CONSOLE_FILE: &str = "run/console.json";

/// QEMU numbers VNC displays from this port: display `n` listens on `5900 + n`.
pub const VNC_BASE_PORT: u16 = 5900;

/// How many VNC displays to try (5900–5999).
const VNC_DISPLAYS: u16 = 100;

/// Where a running VM's screen can be reached, on 127.0.0.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ConsolePorts {
    /// The plain VNC port (`5900 + display`).
    pub vnc: u16,
    /// The VNC-over-WebSocket port the console window connects to.
    pub websocket: u16,
}

impl ConsolePorts {
    /// The VNC display number QEMU's `-vnc host:<n>` takes.
    pub fn vnc_display(&self) -> u16 {
        self.vnc - VNC_BASE_PORT
    }
}

/// What the console window needs to open a running VM's screen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ConsoleAccess {
    /// The VNC-over-WebSocket port on 127.0.0.1.
    pub websocket: u16,
    /// This boot's VNC password.
    pub password: String,
}

/// A fresh random VNC password: 8 letters and digits (VNC uses at most 8 characters).
pub fn new_password() -> String {
    const CHARS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    uuid::Uuid::new_v4().into_bytes()[..8]
        .iter()
        .map(|b| CHARS[*b as usize % CHARS.len()] as char)
        .collect()
}

/// Finds a free VNC port (5900–5999) and a free WebSocket port on 127.0.0.1, skipping
/// `taken` (ports already handed to other VMs whose QEMU may not have bound them yet).
///
/// A port counts as free when it can be bound right now; it is released again at once,
/// so QEMU can take it. Ports handed out in the last [`RESERVE_FOR`] are skipped too
/// (another VM's QEMU may still be starting), and the VNC search starts at a random
/// display, so two programs starting VMs at once rarely pick the same port.
pub fn allocate(taken: &[u16]) -> Result<ConsolePorts> {
    let mut recent = RECENT.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    recent.retain(|_, at| now.duration_since(*at) < RESERVE_FOR);
    let avoid = |p: &u16| taken.contains(p) || recent.contains_key(p);
    let offset = random_u16() % VNC_DISPLAYS;
    let vnc = (0..VNC_DISPLAYS)
        .map(|i| VNC_BASE_PORT + (offset + i) % VNC_DISPLAYS)
        .filter(|p| !avoid(p))
        .find(|&p| bindable(p))
        .ok_or_else(|| Error::Busy("No free VNC port between 5900 and 5999 on this Mac.".into()))?;
    // Let the OS pick; retry a few times if it hands out a port we must avoid.
    for _ in 0..16 {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
            .local_addr()?
            .port();
        if port != vnc && !avoid(&port) {
            recent.insert(vnc, now);
            recent.insert(port, now);
            return Ok(ConsolePorts {
                vnc,
                websocket: port,
            });
        }
    }
    Err(Error::Busy(
        "No free port for the screen's WebSocket.".into(),
    ))
}

/// How long a handed-out port is kept back from the next allocation.
pub const RESERVE_FOR: Duration = Duration::from_secs(30);

/// Ports handed out recently, by this process.
static RECENT: Mutex<BTreeMap<u16, Instant>> = Mutex::new(BTreeMap::new());

fn random_u16() -> u16 {
    let b = uuid::Uuid::new_v4().into_bytes();
    u16::from_le_bytes([b[0], b[1]])
}

fn bindable(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

/// The forwards QEMU sets up: those of the user-mode (NAT) cards, which are the only ones
/// with forwards.
fn active_forwards(nets: &[NetworkConfig]) -> impl Iterator<Item = &PortForward> {
    nets.iter()
        .filter(|n| n.mode == NetworkMode::User)
        .flat_map(|n| &n.port_forwards)
}

/// The host ports the VM's forwards listen on, over all its user-mode cards.
pub fn forwarded_ports(nets: &[NetworkConfig]) -> Vec<u16> {
    active_forwards(nets).map(|f| f.host_port).collect()
}

/// Checks that every port forward can listen on 127.0.0.1 right now, so the VM fails
/// to start with a clear message instead of QEMU's. Ports are released again at once.
pub fn check_forwards(nets: &[NetworkConfig]) -> Result<()> {
    let mut seen: Vec<(Protocol, u16)> = Vec::new();
    for f in active_forwards(nets) {
        let proto = match f.protocol {
            Protocol::Tcp => "TCP",
            Protocol::Udp => "UDP",
        };
        if seen.contains(&(f.protocol, f.host_port)) {
            return Err(Error::InvalidConfig(format!(
                "Two port forwards use {proto} port {} on this Mac. Give each its own port in \
                 Settings → Network.",
                f.host_port
            )));
        }
        seen.push((f.protocol, f.host_port));
        let free = match f.protocol {
            Protocol::Tcp => TcpListener::bind((Ipv4Addr::LOCALHOST, f.host_port)).is_ok(),
            Protocol::Udp => UdpSocket::bind((Ipv4Addr::LOCALHOST, f.host_port)).is_ok(),
        };
        if !free {
            return Err(Error::Busy(format!(
                "{proto} port {} on this Mac is already in use (by another VM or program), so \
                 it can't be forwarded to guest port {}. Choose another host port in Settings → \
                 Network, or stop what uses it.",
                f.host_port, f.guest_port
            )));
        }
    }
    Ok(())
}

/// Records the ports in the bundle's `run/console.json`.
pub fn save(bundle_dir: &Path, ports: &ConsolePorts) -> Result<()> {
    let path = bundle_dir.join(CONSOLE_FILE);
    std::fs::create_dir_all(path.parent().expect("has a parent"))?;
    let json = serde_json::to_string(ports).map_err(std::io::Error::other)?;
    std::fs::write(path, json)?;
    Ok(())
}

/// The ports from `run/console.json`, if it exists and is readable.
pub fn load(bundle_dir: &Path) -> Option<ConsolePorts> {
    let text = std::fs::read_to_string(bundle_dir.join(CONSOLE_FILE)).ok()?;
    serde_json::from_str(&text).ok()
}

/// Deletes `run/console.json` (missing is fine).
pub fn clear(bundle_dir: &Path) {
    let _ = std::fs::remove_file(bundle_dir.join(CONSOLE_FILE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{preset, PortForward};
    use crate::{Arch, OsKind};

    fn net(forwards: &[(Protocol, u16)]) -> NetworkConfig {
        let mut n = preset(Arch::X86_64, OsKind::Linux).networks.remove(0);
        n.mode = NetworkMode::User;
        n.port_forwards = forwards
            .iter()
            .map(|&(protocol, host_port)| PortForward {
                protocol,
                host_port,
                guest_port: 22,
            })
            .collect();
        n
    }

    #[test]
    fn forwards_need_free_distinct_host_ports() {
        let tcp = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let busy = tcp.local_addr().unwrap().port();
        let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let busy_udp = udp.local_addr().unwrap().port();
        // A port free for both TCP and UDP (other tests bind random ports too).
        let free = (0..100)
            .find_map(|_| {
                let t = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok()?;
                let port = t.local_addr().ok()?.port();
                UdpSocket::bind((Ipv4Addr::LOCALHOST, port))
                    .ok()
                    .map(|_| port)
            })
            .expect("a port free for TCP and UDP");
        let one = |forwards: &[(Protocol, u16)]| vec![net(forwards)];
        check_forwards(&[]).unwrap();
        check_forwards(&one(&[])).unwrap();
        check_forwards(&one(&[(Protocol::Tcp, free), (Protocol::Udp, free)])).unwrap();
        let err = check_forwards(&one(&[(Protocol::Tcp, busy)])).unwrap_err();
        assert!(matches!(err, Error::Busy(_)), "{err:?}");
        assert!(
            err.to_string().contains(&format!("TCP port {busy}")),
            "{err}"
        );
        assert!(matches!(
            check_forwards(&one(&[(Protocol::Udp, busy_udp)])),
            Err(Error::Busy(_))
        ));
        assert!(matches!(
            check_forwards(&one(&[(Protocol::Tcp, free), (Protocol::Tcp, free)])),
            Err(Error::InvalidConfig(_))
        ));
        // The same port on two cards clashes too.
        assert!(matches!(
            check_forwards(&[net(&[(Protocol::Tcp, free)]), net(&[(Protocol::Tcp, free)])]),
            Err(Error::InvalidConfig(_))
        ));
        // A vmnet card's forwards are not used.
        let mut shared = net(&[(Protocol::Tcp, busy)]);
        shared.mode = NetworkMode::VmnetShared;
        check_forwards(std::slice::from_ref(&shared)).unwrap();
        assert!(forwarded_ports(std::slice::from_ref(&shared)).is_empty());
        assert_eq!(
            forwarded_ports(&[
                shared,
                net(&[(Protocol::Tcp, 2222)]),
                net(&[(Protocol::Udp, 53)])
            ]),
            [2222, 53]
        );
    }

    #[test]
    fn allocates_two_distinct_bindable_ports() {
        let p = allocate(&[]).unwrap();
        assert!((5900..6000).contains(&p.vnc));
        assert_ne!(p.vnc, p.websocket);
        assert_eq!(p.vnc_display(), p.vnc - 5900);
    }

    #[test]
    fn skips_taken_and_busy_ports() {
        let first = allocate(&[]).unwrap();
        // Taken by another VM.
        let second = allocate(&[first.vnc, first.websocket]).unwrap();
        assert_ne!(second.vnc, first.vnc);
        assert_ne!(second.websocket, first.websocket);
        // Handed out a moment ago: kept back even when not passed in `taken`.
        let third = allocate(&[]).unwrap();
        assert!(![first.vnc, second.vnc].contains(&third.vnc));
        assert!(![first.websocket, second.websocket].contains(&third.websocket));
        // Bound by some other program: never picked.
        let busy: Vec<TcpListener> = (5900..6000)
            .filter_map(|p| TcpListener::bind((Ipv4Addr::LOCALHOST, p)).ok())
            .take(3)
            .collect();
        let held: Vec<u16> = busy
            .iter()
            .map(|l| l.local_addr().unwrap().port())
            .collect();
        let fourth = allocate(&[]).unwrap();
        assert!(!held.contains(&fourth.vnc), "{held:?} {fourth:?}");
    }

    #[test]
    fn passwords_are_8_alphanumerics_and_differ() {
        let a = new_password();
        assert_eq!(a.len(), 8);
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric()), "{a}");
        assert_ne!(a, new_password());
    }

    #[test]
    fn save_load_clear_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), None);
        let p = ConsolePorts {
            vnc: 5903,
            websocket: 41234,
        };
        save(dir.path(), &p).unwrap();
        assert_eq!(load(dir.path()), Some(p));
        clear(dir.path());
        assert_eq!(load(dir.path()), None);
        clear(dir.path());
    }
}
