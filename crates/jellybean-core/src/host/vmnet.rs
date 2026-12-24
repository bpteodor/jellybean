//! socket_vmnet: the root daemon that gives guests vmnet "shared" or "bridged" networking
//! (see `docs/research/vmnet.md`). This module finds its sockets: first those of Jellybean's own
//! daemons (installed from Preferences → Network, see [`super::vmnet_service`]), then those of a
//! Homebrew service set up by hand.

use std::path::{Path, PathBuf};

use serde::Serialize;
use specta::Type;

use crate::config::{NetworkConfig, NetworkMode};
use crate::{Error, Result};

/// Where Homebrew's socket_vmnet puts its sockets: Apple Silicon first, then Intel.
pub const SOCKET_DIRS: [&str; 2] = ["/opt/homebrew/var/run", "/usr/local/var/run"];
/// File name of the shared-mode socket.
pub const SHARED_SOCKET: &str = "socket_vmnet";
/// Prefix of a bridged-mode socket; the host interface follows, e.g. `socket_vmnet.bridged.en0`.
pub const BRIDGED_PREFIX: &str = "socket_vmnet.bridged.";

/// The one-time setup, shown when a socket is missing. Each line is a command to run.
pub const SETUP_SHARED: &str = "brew install socket_vmnet\nsudo brew services start socket_vmnet";

/// What socket_vmnet offers on this host.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
pub struct VmnetInfo {
    /// The shared-mode socket, if one is there.
    pub shared: Option<PathBuf>,
    /// Bridged-mode sockets, one per host interface, sorted by interface.
    pub bridged: Vec<BridgedSocket>,
}

/// A socket_vmnet instance bridged to host interface `interface`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct BridgedSocket {
    pub interface: String,
    pub socket: PathBuf,
}

/// True when `path` is a unix socket.
fn is_socket(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::FileTypeExt;
        std::fs::metadata(path).is_ok_and(|m| m.file_type().is_socket())
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

/// Looks for the sockets of Jellybean's daemons in `run_dir`, then for socket_vmnet's in `dirs`
/// (the first socket found wins per network).
pub fn detect_managed_in(run_dir: &Path, dirs: &[PathBuf]) -> VmnetInfo {
    use super::vmnet_service::ManagedNetwork;
    let mut info = VmnetInfo::default();
    if let Ok(entries) = std::fs::read_dir(run_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !is_socket(&entry.path()) {
                continue;
            }
            match ManagedNetwork::from_label(&name) {
                Some(ManagedNetwork::Shared) => info.shared = Some(entry.path()),
                Some(ManagedNetwork::Bridged(interface)) => info.bridged.push(BridgedSocket {
                    interface,
                    socket: entry.path(),
                }),
                None => {}
            }
        }
    }
    let homebrew = detect_in(dirs);
    if info.shared.is_none() {
        info.shared = homebrew.shared;
    }
    for b in homebrew.bridged {
        if !info.bridged.iter().any(|m| m.interface == b.interface) {
            info.bridged.push(b);
        }
    }
    info.bridged.sort_by(|a, b| a.interface.cmp(&b.interface));
    info
}

/// Looks for socket_vmnet's sockets in `dirs` (the first directory that has one wins per mode).
pub fn detect_in(dirs: &[PathBuf]) -> VmnetInfo {
    let mut info = VmnetInfo::default();
    for dir in dirs {
        let shared = dir.join(SHARED_SOCKET);
        if info.shared.is_none() && is_socket(&shared) {
            info.shared = Some(shared);
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(interface) = name.strip_prefix(BRIDGED_PREFIX) else {
                continue;
            };
            if !valid_interface(interface)
                || info.bridged.iter().any(|b| b.interface == interface)
                || !is_socket(&entry.path())
            {
                continue;
            }
            info.bridged.push(BridgedSocket {
                interface: interface.to_owned(),
                socket: entry.path(),
            });
        }
    }
    info.bridged.sort_by(|a, b| a.interface.cmp(&b.interface));
    info
}

/// Jellybean's sockets, then Homebrew's.
pub fn detect() -> VmnetInfo {
    detect_managed_in(
        Path::new(super::vmnet_service::RUN_DIR),
        &SOCKET_DIRS.map(PathBuf::from),
    )
}

/// A host interface name as macOS uses them (`en0`, `bridge100`): 1–15 letters and digits.
pub fn valid_interface(name: &str) -> bool {
    (1..=15).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The setup commands for a bridged socket on `interface`: one socket_vmnet instance per
/// interface, run as root (the same commands Settings → Network shows).
pub fn setup_bridged(interface: &str) -> String {
    format!(
        "brew install socket_vmnet\n\
         sudo \"$(brew --prefix)/opt/socket_vmnet/bin/socket_vmnet\" --vmnet-mode=bridged \
         --vmnet-interface={interface} \"$(brew --prefix)/var/run/{BRIDGED_PREFIX}{interface}\""
    )
}

/// The socket file name for a vmnet mode (`None` for the other modes).
fn socket_name(net: &NetworkConfig) -> Option<String> {
    match net.mode {
        NetworkMode::User => None,
        NetworkMode::VmnetShared => Some(SHARED_SOCKET.to_owned()),
        NetworkMode::VmnetBridged => Some(format!(
            "{BRIDGED_PREFIX}{}",
            net.bridge_interface.as_deref().unwrap_or_default()
        )),
    }
}

/// The socket a vmnet-mode VM would use: the one found, else where Homebrew puts it.
/// For the command-line preview; nothing is checked. `None` for the other modes.
pub fn preview_socket(net: &NetworkConfig, info: &VmnetInfo) -> Option<PathBuf> {
    let name = socket_name(net)?;
    let found = match net.mode {
        NetworkMode::VmnetShared => info.shared.clone(),
        _ => info
            .bridged
            .iter()
            .find(|b| Some(b.interface.as_str()) == net.bridge_interface.as_deref())
            .map(|b| b.socket.clone()),
    };
    Some(found.unwrap_or_else(|| Path::new(SOCKET_DIRS[0]).join(name)))
}

/// The socket a VM in a vmnet mode connects to, checked to accept a connection now;
/// `None` for the other modes. The error explains the setup.
pub fn socket_for(net: &NetworkConfig, info: &VmnetInfo) -> Result<Option<PathBuf>> {
    let (socket, what, setup) = match net.mode {
        NetworkMode::User => return Ok(None),
        NetworkMode::VmnetShared => (
            info.shared.clone(),
            "shared networking".to_owned(),
            SETUP_SHARED.to_owned(),
        ),
        NetworkMode::VmnetBridged => {
            let interface = net.bridge_interface.as_deref().unwrap_or_default();
            (
                info.bridged
                    .iter()
                    .find(|b| b.interface == interface)
                    .map(|b| b.socket.clone()),
                format!("bridged networking on {interface}"),
                setup_bridged(interface),
            )
        }
    };
    let Some(socket) = socket else {
        return Err(Error::InvalidConfig(format!(
            "socket_vmnet, which {what} needs, is not set up on this Mac. Run once in Terminal:\n\
             {setup}\nOr choose \"Shared (NAT)\" in Settings → Network."
        )));
    };
    check_accepts(&socket, &what)?;
    Ok(Some(socket))
}

/// [`socket_for`] each card, by index.
pub fn sockets_for(nets: &[NetworkConfig], info: &VmnetInfo) -> Result<Vec<Option<PathBuf>>> {
    nets.iter().map(|n| socket_for(n, info)).collect()
}

/// [`preview_socket`] each card, by index.
pub fn preview_sockets(nets: &[NetworkConfig], info: &VmnetInfo) -> Vec<Option<PathBuf>> {
    nets.iter().map(|n| preview_socket(n, info)).collect()
}

/// Connects to `socket` and closes again, so a stopped daemon fails the start with a clear
/// message instead of QEMU's.
fn check_accepts(socket: &Path, what: &str) -> Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::net::UnixStream::connect(socket)
            .map(drop)
            .map_err(|e| {
                Error::InvalidConfig(format!(
                    "socket_vmnet ({what}) does not answer at {}: {e}. Start it with \
                     `sudo brew services start socket_vmnet`.",
                    socket.display()
                ))
            })
    }
    #[cfg(not(unix))]
    {
        let _ = (socket, what);
        Err(Error::InvalidConfig(
            "vmnet networking is only available on macOS.".into(),
        ))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    fn tmp() -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix("jbvm")
            .tempdir_in("/tmp")
            .unwrap()
    }

    fn net(mode: NetworkMode, iface: Option<&str>) -> NetworkConfig {
        NetworkConfig {
            mode,
            bridge_interface: iface.map(str::to_owned),
            ..NetworkConfig::default()
        }
    }

    #[test]
    fn finds_shared_and_bridged_sockets() {
        let dir = tmp();
        let _shared = UnixListener::bind(dir.path().join(SHARED_SOCKET)).unwrap();
        let _en1 = UnixListener::bind(dir.path().join("socket_vmnet.bridged.en1")).unwrap();
        let _en0 = UnixListener::bind(dir.path().join("socket_vmnet.bridged.en0")).unwrap();
        // Not sockets, or not an interface name: ignored.
        std::fs::write(dir.path().join("socket_vmnet.bridged.en2"), "").unwrap();
        let _bad = UnixListener::bind(dir.path().join("socket_vmnet.bridged.e-0")).unwrap();
        let info = detect_in(&[dir.path().to_path_buf()]);
        assert_eq!(info.shared, Some(dir.path().join(SHARED_SOCKET)));
        let ifaces: Vec<_> = info.bridged.iter().map(|b| b.interface.as_str()).collect();
        assert_eq!(ifaces, ["en0", "en1"]);
    }

    #[test]
    fn jellybean_sockets_come_first() {
        let run = tmp();
        let brew = tmp();
        let _m_shared = UnixListener::bind(run.path().join("dev.jellybean.vmnet.shared")).unwrap();
        let _m_en0 =
            UnixListener::bind(run.path().join("dev.jellybean.vmnet.bridged.en0")).unwrap();
        let _other = UnixListener::bind(run.path().join("unrelated")).unwrap();
        let _b_shared = UnixListener::bind(brew.path().join(SHARED_SOCKET)).unwrap();
        let _b_en0 = UnixListener::bind(brew.path().join("socket_vmnet.bridged.en0")).unwrap();
        let _b_en1 = UnixListener::bind(brew.path().join("socket_vmnet.bridged.en1")).unwrap();
        let info = detect_managed_in(run.path(), &[brew.path().to_path_buf()]);
        assert_eq!(
            info.shared,
            Some(run.path().join("dev.jellybean.vmnet.shared"))
        );
        assert_eq!(
            info.bridged,
            [
                BridgedSocket {
                    interface: "en0".into(),
                    socket: run.path().join("dev.jellybean.vmnet.bridged.en0"),
                },
                BridgedSocket {
                    interface: "en1".into(),
                    socket: brew.path().join("socket_vmnet.bridged.en1"),
                },
            ]
        );
    }

    #[test]
    fn nothing_found_in_missing_dirs() {
        assert_eq!(
            detect_in(&[PathBuf::from("/nonexistent/jellybean")]),
            VmnetInfo::default()
        );
    }

    #[test]
    fn socket_for_checks_the_daemon_answers() {
        let dir = tmp();
        let path = dir.path().join(SHARED_SOCKET);
        let listener = UnixListener::bind(&path).unwrap();
        let info = detect_in(&[dir.path().to_path_buf()]);
        let shared = net(NetworkMode::VmnetShared, None);
        assert_eq!(socket_for(&shared, &info).unwrap(), Some(path.clone()));
        // The daemon went away but left its socket file behind. Not done by just dropping the
        // listener: on macOS a child spawned by a parallel test can inherit its fd (std sets
        // CLOEXEC after socket()) and keep it accepting. A datagram socket file never accepts.
        drop(listener);
        std::fs::remove_file(&path).unwrap();
        let _stale = std::os::unix::net::UnixDatagram::bind(&path).unwrap();
        let err = socket_for(&shared, &info).unwrap_err().to_string();
        assert!(err.contains("does not answer"), "{err}");
    }

    #[test]
    fn missing_socket_explains_the_setup() {
        let info = VmnetInfo::default();
        let err = socket_for(&net(NetworkMode::VmnetShared, None), &info)
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("sudo brew services start socket_vmnet"),
            "{err}"
        );
        let err = socket_for(&net(NetworkMode::VmnetBridged, Some("en0")), &info)
            .unwrap_err()
            .to_string();
        assert!(err.contains("bridged networking on en0"), "{err}");
        assert!(err.contains("--vmnet-interface=en0"), "{err}");
    }

    #[test]
    fn bridged_picks_the_interface_socket() {
        let dir = tmp();
        let path = dir.path().join("socket_vmnet.bridged.en0");
        let _l = UnixListener::bind(&path).unwrap();
        let info = detect_in(&[dir.path().to_path_buf()]);
        let got = socket_for(&net(NetworkMode::VmnetBridged, Some("en0")), &info).unwrap();
        assert_eq!(got, Some(path));
        assert!(socket_for(&net(NetworkMode::VmnetBridged, Some("en1")), &info).is_err());
    }

    #[test]
    fn other_modes_need_no_socket() {
        let info = VmnetInfo::default();
        assert_eq!(
            socket_for(&net(NetworkMode::User, None), &info).unwrap(),
            None
        );
    }

    #[test]
    fn preview_falls_back_to_the_homebrew_path() {
        let info = VmnetInfo::default();
        assert_eq!(
            preview_socket(&net(NetworkMode::VmnetShared, None), &info),
            Some(PathBuf::from("/opt/homebrew/var/run/socket_vmnet"))
        );
        assert_eq!(
            preview_socket(&net(NetworkMode::VmnetBridged, Some("en0")), &info),
            Some(PathBuf::from(
                "/opt/homebrew/var/run/socket_vmnet.bridged.en0"
            ))
        );
        assert_eq!(preview_socket(&net(NetworkMode::User, None), &info), None);
    }

    #[test]
    fn interface_names() {
        assert!(valid_interface("en0"));
        assert!(valid_interface("bridge100"));
        assert!(!valid_interface(""));
        assert!(!valid_interface("en0;rm"));
        assert!(!valid_interface("a-very-long-interface"));
    }
}
