//! Loopback ports for a VM's screen: QEMU's VNC server and its WebSocket.
//!
//! Ports are chosen when the VM starts and kept as runtime state: in the supervisor
//! and in `run/console.json` (so a VM adopted by a later session of the app can be
//! reached again). They never go into `vm.toml`.

use std::net::{Ipv4Addr, TcpListener};
use std::path::Path;

use serde::{Deserialize, Serialize};
use specta::Type;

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

/// Finds a free VNC port (5900–5999) and a free WebSocket port on 127.0.0.1, skipping
/// `taken` (ports already handed to other VMs whose QEMU may not have bound them yet).
///
/// A port counts as free when it can be bound right now; it is released again at once,
/// so QEMU can take it.
pub fn allocate(taken: &[u16]) -> Result<ConsolePorts> {
    let vnc = (VNC_BASE_PORT..VNC_BASE_PORT + VNC_DISPLAYS)
        .filter(|p| !taken.contains(p))
        .find(|&p| bindable(p))
        .ok_or_else(|| Error::Busy("No free VNC port between 5900 and 5999 on this Mac.".into()))?;
    // Let the OS pick; retry a few times if it hands out a port we must avoid.
    for _ in 0..16 {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
            .local_addr()?
            .port();
        if port != vnc && !taken.contains(&port) {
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

fn bindable(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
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

    #[test]
    fn allocates_two_distinct_bindable_ports() {
        let p = allocate(&[]).unwrap();
        assert!((5900..6000).contains(&p.vnc));
        assert_ne!(p.vnc, p.websocket);
        assert_eq!(p.vnc_display(), p.vnc - 5900);
        assert!(bindable(p.vnc));
        assert!(bindable(p.websocket));
    }

    #[test]
    fn skips_taken_and_busy_ports() {
        let first = allocate(&[]).unwrap();
        // Taken by another VM.
        let second = allocate(&[first.vnc, first.websocket]).unwrap();
        assert_ne!(second.vnc, first.vnc);
        assert_ne!(second.websocket, first.websocket);
        // Bound by some other program.
        let _busy = TcpListener::bind((Ipv4Addr::LOCALHOST, first.vnc)).unwrap();
        let third = allocate(&[]).unwrap();
        assert_ne!(third.vnc, first.vnc);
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
