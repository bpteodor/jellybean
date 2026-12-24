//! Jellybean's own socket_vmnet daemons: what to install so Shared (vmnet) and Bridged networks
//! work without Terminal commands. Everything here is pure: it builds the launchd plists and
//! the one script that runs with administrator rights. See `docs/decisions/vmnet-service.md`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;

use super::vmnet::valid_interface;
use crate::{Error, Result};

/// The prefix of every launchd label, plist name and socket name.
pub const LABEL_PREFIX: &str = "dev.jellybean.vmnet.";
/// The root-owned folder holding the copy of socket_vmnet that runs as root.
pub const INSTALL_DIR: &str = "/Library/Application Support/Jellybean/vmnet";
/// Where launchd finds the daemons.
pub const LAUNCHD_DIR: &str = "/Library/LaunchDaemons";
/// Where the sockets are made (cleared at boot; socket_vmnet makes them again).
pub const RUN_DIR: &str = "/var/run";
/// The gateway of the shared network: not Homebrew's or Lima's 192.168.105.1, so both can run.
pub const SHARED_GATEWAY: &str = "192.168.107.1";
/// Users who may connect VMs: every normal account is in `staff`.
pub const SOCKET_GROUP: &str = "staff";

/// The binary launchd runs.
pub fn installed_binary() -> PathBuf {
    Path::new(INSTALL_DIR).join("socket_vmnet")
}

/// The networks the user wants: Shared on or off, and the interfaces to bridge to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct VmnetDesired {
    pub shared: bool,
    pub bridged: Vec<String>,
}

impl VmnetDesired {
    /// The networks, Shared first, bridged ones sorted and without repeats. Refuses an
    /// interface name that is not like `en0`.
    pub fn networks(&self) -> Result<Vec<ManagedNetwork>> {
        let mut out = Vec::new();
        if self.shared {
            out.push(ManagedNetwork::Shared);
        }
        let mut bridged = self.bridged.clone();
        bridged.sort();
        bridged.dedup();
        for iface in bridged {
            if !valid_interface(&iface) {
                return Err(Error::InvalidConfig(format!(
                    "\"{iface}\" is not a network interface name (like en0)."
                )));
            }
            out.push(ManagedNetwork::Bridged(iface));
        }
        Ok(out)
    }
}

/// One daemon: a socket_vmnet instance for one network.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManagedNetwork {
    Shared,
    Bridged(String),
}

impl ManagedNetwork {
    /// `dev.jellybean.vmnet.shared` / `dev.jellybean.vmnet.bridged.en0`: the launchd label, and
    /// the plist's and socket's file name.
    pub fn label(&self) -> String {
        match self {
            ManagedNetwork::Shared => format!("{LABEL_PREFIX}shared"),
            ManagedNetwork::Bridged(i) => format!("{LABEL_PREFIX}bridged.{i}"),
        }
    }

    /// The network a label (or plist / socket file name) belongs to.
    pub fn from_label(label: &str) -> Option<ManagedNetwork> {
        let rest = label.strip_prefix(LABEL_PREFIX)?;
        if rest == "shared" {
            return Some(ManagedNetwork::Shared);
        }
        let iface = rest.strip_prefix("bridged.")?;
        valid_interface(iface).then(|| ManagedNetwork::Bridged(iface.to_owned()))
    }

    pub fn socket(&self) -> PathBuf {
        Path::new(RUN_DIR).join(self.label())
    }

    pub fn plist_path(&self) -> PathBuf {
        Path::new(LAUNCHD_DIR).join(format!("{}.plist", self.label()))
    }

    /// socket_vmnet's arguments, the binary first.
    pub fn program_arguments(&self) -> Vec<String> {
        let mut args = vec![
            installed_binary().to_string_lossy().into_owned(),
            format!("--socket-group={SOCKET_GROUP}"),
        ];
        match self {
            ManagedNetwork::Shared => {
                args.push("--vmnet-mode=shared".into());
                args.push(format!("--vmnet-gateway={SHARED_GATEWAY}"));
            }
            ManagedNetwork::Bridged(i) => {
                args.push("--vmnet-mode=bridged".into());
                args.push(format!("--vmnet-interface={i}"));
            }
        }
        args.push(self.socket().to_string_lossy().into_owned());
        args
    }

    /// The launchd plist: started at boot, restarted when it exits, logging to `/var/log`.
    pub fn plist(&self) -> String {
        let label = self.label();
        let mut args = String::new();
        for a in self.program_arguments() {
            let _ = writeln!(args, "        <string>{}</string>", xml_escape(&a));
        }
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
{args}    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>UserName</key>
    <string>root</string>
    <key>StandardOutPath</key>
    <string>/var/log/{label}.log</string>
    <key>StandardErrorPath</key>
    <string>/var/log/{label}.log</string>
</dict>
</plist>
"#
        )
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `s` as one word for `/bin/sh`: in single quotes, with each `'` written as `'\''`.
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The heredoc end marker of a plist; a plist never contains it.
const EOF_MARK: &str = "JELLYBEAN_PLIST_END";

/// The script that makes the installed daemons match `desired`, run as root by `/bin/sh`.
/// `source` is socket_vmnet from Homebrew, copied in so root never runs a file an admin user
/// can replace; `None` keeps the copy already installed (it must exist when a network is
/// wanted). With nothing wanted, it removes everything Jellybean installed.
pub fn apply_script(desired: &VmnetDesired, source: Option<&Path>) -> Result<String> {
    let wanted = desired.networks()?;
    let labels: Vec<String> = wanted.iter().map(ManagedNetwork::label).collect();
    let parent = Path::new(INSTALL_DIR)
        .parent()
        .expect("has a parent")
        .to_string_lossy()
        .into_owned();
    let mut s = String::new();
    s.push_str("set -eu\n");
    let _ = writeln!(s, "D={}", sh_quote(INSTALL_DIR));
    let _ = writeln!(s, "B={}", sh_quote(&installed_binary().to_string_lossy()));
    let _ = writeln!(s, "L={}", sh_quote(LAUNCHD_DIR));
    // 1. The binary.
    if !wanted.is_empty() {
        match source {
            Some(src) => {
                let _ = writeln!(
                    s,
                    "install -d -o root -g wheel -m 0755 {} \"$D\"",
                    sh_quote(&parent)
                );
                let _ = writeln!(
                    s,
                    "install -o root -g wheel -m 0755 {} \"$B\"",
                    sh_quote(&src.to_string_lossy())
                );
            }
            None => {
                s.push_str(
                    "[ -x \"$B\" ] || { echo \"socket_vmnet is not installed in $D\" >&2; exit 1; }\n",
                );
            }
        }
    }
    // 2. Daemons that are no longer wanted.
    let _ = writeln!(s, "for f in \"$L\"/{LABEL_PREFIX}*.plist; do");
    s.push_str("  [ -e \"$f\" ] || continue\n");
    s.push_str("  l=$(basename \"$f\" .plist)\n");
    let _ = writeln!(
        s,
        "  case \" {} \" in *\" $l \"*) continue ;; esac",
        labels.join(" ")
    );
    s.push_str("  launchctl bootout \"system/$l\" 2>/dev/null || true\n");
    let _ = writeln!(s, "  rm -f \"$f\" {}/\"$l\"", sh_quote(RUN_DIR));
    s.push_str("done\n");
    // 3. Each wanted daemon, restarted so it runs the binary just copied.
    for net in &wanted {
        let label = net.label();
        let plist = sh_quote(&net.plist_path().to_string_lossy());
        let _ = write!(
            s,
            "cat > {plist} <<'{EOF_MARK}'\n{}{EOF_MARK}\n",
            net.plist()
        );
        let _ = writeln!(s, "chown root:wheel {plist}");
        let _ = writeln!(s, "chmod 0644 {plist}");
        let _ = writeln!(s, "launchctl bootout system/{label} 2>/dev/null || true");
        // Right after a bootout launchd may still be tearing the old job down.
        let _ = writeln!(
            s,
            "n=0; until launchctl bootstrap system {plist} 2>/dev/null; do \
             n=$((n+1)); [ $n -lt 10 ] || {{ echo \"launchd did not start {label}\" >&2; exit 1; }}; \
             sleep 0.5; done"
        );
    }
    // 4. Nothing wanted: the binary goes too.
    if wanted.is_empty() {
        s.push_str("rm -rf \"$D\"\n");
        let _ = writeln!(s, "rmdir {} 2>/dev/null || true", sh_quote(&parent));
    }
    Ok(s)
}

/// The script that removes every daemon, socket and the binary Jellybean installed.
pub fn uninstall_script() -> String {
    apply_script(&VmnetDesired::default(), None).expect("nothing to validate")
}

/// The password prompt's text for `desired` (macOS shows it in the administrator dialog).
pub fn prompt(desired: &VmnetDesired) -> String {
    let n = desired.networks().map(|n| n.len()).unwrap_or(0);
    if n == 0 {
        "Jellybean wants to remove its virtual networks.".into()
    } else {
        "Jellybean wants to set up virtual networks for your VMs (Shared and Bridged \
         networking)."
            .into()
    }
}

/// `osascript`'s arguments to run `script` as root after the administrator dialog. The script
/// and the prompt are arguments of the AppleScript, never part of its source.
pub fn osascript_args(script: &str, prompt: &str) -> Vec<String> {
    vec![
        "-e".into(),
        "on run argv".into(),
        "-e".into(),
        "do shell script (item 1 of argv) with prompt (item 2 of argv) with administrator privileges"
            .into(),
        "-e".into(),
        "end run".into(),
        script.into(),
        prompt.into(),
    ]
}

/// osascript's message when the user clicks Cancel in the password dialog.
pub fn is_cancelled(stderr: &str) -> bool {
    stderr.contains("(-128)") || stderr.contains("User canceled")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn desired(shared: bool, bridged: &[&str]) -> VmnetDesired {
        VmnetDesired {
            shared,
            bridged: bridged.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    #[test]
    fn labels_and_paths() {
        let b = ManagedNetwork::Bridged("en0".into());
        assert_eq!(b.label(), "dev.jellybean.vmnet.bridged.en0");
        assert_eq!(
            b.socket(),
            Path::new("/var/run/dev.jellybean.vmnet.bridged.en0")
        );
        assert_eq!(
            b.plist_path(),
            Path::new("/Library/LaunchDaemons/dev.jellybean.vmnet.bridged.en0.plist")
        );
        for n in [ManagedNetwork::Shared, b] {
            assert_eq!(ManagedNetwork::from_label(&n.label()), Some(n));
        }
        assert_eq!(
            ManagedNetwork::from_label("dev.jellybean.vmnet.bridged.e;0"),
            None
        );
        assert_eq!(
            ManagedNetwork::from_label("homebrew.mxcl.socket_vmnet"),
            None
        );
    }

    #[test]
    fn desired_networks_are_sorted_unique_and_checked() {
        assert_eq!(
            desired(true, &["en1", "en0", "en1"]).networks().unwrap(),
            [
                ManagedNetwork::Shared,
                ManagedNetwork::Bridged("en0".into()),
                ManagedNetwork::Bridged("en1".into()),
            ]
        );
        assert!(desired(false, &["en0; rm -rf /"]).networks().is_err());
        assert!(apply_script(&desired(false, &["$(id)"]), None).is_err());
    }

    #[test]
    fn program_arguments() {
        assert_eq!(
            ManagedNetwork::Shared.program_arguments(),
            [
                "/Library/Application Support/Jellybean/vmnet/socket_vmnet",
                "--socket-group=staff",
                "--vmnet-mode=shared",
                "--vmnet-gateway=192.168.107.1",
                "/var/run/dev.jellybean.vmnet.shared",
            ]
        );
        assert_eq!(
            ManagedNetwork::Bridged("en0".into()).program_arguments()[2..4],
            ["--vmnet-mode=bridged", "--vmnet-interface=en0"]
        );
    }

    #[test]
    fn plist_is_valid() {
        let plist = ManagedNetwork::Bridged("en0".into()).plist();
        assert!(plist.contains("<string>dev.jellybean.vmnet.bridged.en0</string>"));
        assert!(plist.contains("<key>KeepAlive</key>\n    <true/>"));
        // plutil is on every Mac; skip elsewhere.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.plist");
        std::fs::write(&path, &plist).unwrap();
        if let Ok(out) = Command::new("/usr/bin/plutil")
            .arg("-lint")
            .arg(&path)
            .output()
        {
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stdout)
            );
        }
    }

    #[test]
    fn sh_quote_survives_the_shell() {
        for s in ["plain", "with space", "it's", "$(id) `id` \"q\" \\ ;&|"] {
            let out = Command::new("/bin/sh")
                .arg("-c")
                .arg(format!("printf %s {}", sh_quote(s)))
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&out.stdout), s);
        }
    }

    #[test]
    fn apply_script_installs_wanted_and_removes_the_rest() {
        let src = Path::new("/opt/homebrew/Cellar/socket_vmnet/1.2.2/bin/socket_vmnet");
        let s = apply_script(&desired(true, &["en0"]), Some(src)).unwrap();
        assert!(s.starts_with("set -eu\n"), "{s}");
        assert!(s.contains(
            "install -o root -g wheel -m 0755 '/opt/homebrew/Cellar/socket_vmnet/1.2.2/bin/socket_vmnet' \"$B\""
        ));
        assert!(
            s.contains("case \" dev.jellybean.vmnet.shared dev.jellybean.vmnet.bridged.en0 \" in")
        );
        for label in [
            "dev.jellybean.vmnet.shared",
            "dev.jellybean.vmnet.bridged.en0",
        ] {
            assert!(s.contains(&format!(
                "launchctl bootstrap system '/Library/LaunchDaemons/{label}.plist'"
            )));
        }
        assert!(!s.contains("rm -rf"));
        // Without a source, the installed copy must be there.
        let keep = apply_script(&desired(true, &[]), None).unwrap();
        assert!(keep.contains("[ -x \"$B\" ]"));
        assert!(!keep.contains("install -o root"));
    }

    #[test]
    fn uninstall_removes_everything() {
        let s = uninstall_script();
        assert!(s.contains("case \"  \" in"), "{s}");
        assert!(s.contains("launchctl bootout \"system/$l\""));
        assert!(s.contains("rm -rf \"$D\""));
        assert!(!s.contains("bootstrap"));
    }

    /// The whole script parses (`sh -n`), with the plists inside it.
    #[test]
    fn scripts_parse() {
        for script in [
            apply_script(
                &desired(true, &["en0", "en1"]),
                Some(Path::new("/x/it's/socket_vmnet")),
            )
            .unwrap(),
            uninstall_script(),
        ] {
            let out = Command::new("/bin/sh")
                .arg("-n")
                .arg("-c")
                .arg(&script)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}\n{script}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }

    /// Step 2 runs for real in a sandbox folder: only unwanted plists go.
    #[test]
    fn cleanup_loop_keeps_only_wanted() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["shared", "bridged.en0", "bridged.en1"] {
            std::fs::write(dir.path().join(format!("{LABEL_PREFIX}{name}.plist")), "").unwrap();
        }
        std::fs::write(dir.path().join("other.plist"), "").unwrap();
        let script = apply_script(&desired(true, &["en1"]), None).unwrap();
        let start = script.find("for f in").unwrap();
        let end = script.find("done\n").unwrap() + 5;
        // launchctl is stubbed out; the folders point at the sandbox.
        let body = format!(
            "set -eu\nlaunchctl() {{ :; }}\nL={}\n{}",
            sh_quote(&dir.path().to_string_lossy()),
            script[start..end]
                .replace(&sh_quote(RUN_DIR), &sh_quote(&dir.path().to_string_lossy()))
        );
        let out = Command::new("/bin/sh")
            .arg("-c")
            .arg(&body)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let mut left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                "dev.jellybean.vmnet.bridged.en1.plist",
                "dev.jellybean.vmnet.shared.plist",
                "other.plist"
            ]
        );
    }

    #[test]
    fn osascript_passes_script_as_an_argument() {
        let args = osascript_args("echo \"hi\"", "Prompt");
        assert_eq!(args[6], "echo \"hi\"");
        assert_eq!(args[7], "Prompt");
        assert!(args[3].contains("with administrator privileges"));
        assert!(is_cancelled("execution error: User canceled. (-128)"));
        assert!(!is_cancelled("execution error: something else (1)"));
    }
}
