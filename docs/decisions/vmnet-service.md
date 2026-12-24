# Managed vmnet service (M10.3)

Decided with the user on 2026-12-24. Background: `docs/research/vmnet.md`.

## Problem

Shared (vmnet) and Bridged networking need [socket_vmnet](https://github.com/lima-vm/socket_vmnet)
running as root. Before M10, Jellybean only looked for its sockets. When a socket was missing it
showed `sudo …` lines to paste into Terminal, one daemon per bridged interface. The user wants
no Terminal step: networks are managed in the app, in **Preferences → Network**.

## Decisions

| Question | Choice | Why |
|---|---|---|
| How root gets involved | The standard macOS administrator dialog (`osascript … with administrator privileges`), once per change | Works with the ad-hoc signed app. SMAppService needs a Developer ID (M9.2.4 is blocked) |
| Where socket_vmnet comes from | Homebrew. If it's missing, Jellybean runs `brew install socket_vmnet` (no root needed) | Same source as QEMU (M9.1). Nothing to build or bundle |
| What runs as root | A **copy** of the binary in a root-owned folder, never the Homebrew file | An admin user can replace files under `/opt/homebrew`. A daemon running that path as root would hand root to anything that swaps it (socket_vmnet README, "Caveats") |
| When the daemons run | launchd starts them at boot and restarts them (`RunAtLoad`, `KeepAlive`) | QEMU can connect at any time, with no prompt per VM start. An idle daemon costs almost nothing |

## Layout

| What | Path | Owner, mode |
|---|---|---|
| Binary copy | `/Library/Application Support/Jellybean/vmnet/socket_vmnet` | root:wheel 0755 (folder too) |
| Shared daemon, one per shared network | `/Library/LaunchDaemons/dev.jellybean.vmnet.shared.<name>.plist` | root:wheel 0644 |
| Bridged daemon, one per interface | `/Library/LaunchDaemons/dev.jellybean.vmnet.bridged.<if>.plist` | root:wheel 0644 |
| Sockets | `/var/run/dev.jellybean.vmnet.shared.<name>`, `/var/run/dev.jellybean.vmnet.bridged.<if>` | root:staff 0770 (set by socket_vmnet, `--socket-group=staff`) |
| Logs | `/var/log/dev.jellybean.vmnet.<name>.log` | root |

The launchd label is also the socket's file name and the plist's name, so status needs no extra state.
`/var/run` is cleared at boot, and socket_vmnet creates its socket again when launchd starts it.

Each shared network is one socket_vmnet in shared mode with `--vmnet-gateway`, `--vmnet-mask` and
`--vmnet-dhcp-end` (socket_vmnet starts DHCP at gateway + 1). Names are 1–20 of `a-z0-9-`, so they
fit in a label. The settings live only in the plist's `ProgramArguments`; status reads them back, so
there is still no extra state file. Both sides check the subnets before the password dialog: private
range, mask /8–/30, gateway and DHCP end inside the subnet, no two networks overlapping.

The first network, `default`, uses gateway **192.168.107.1**. That is a different subnet from
Homebrew's and Lima's 192.168.105.1, so both can run side by side. A Homebrew shared socket counts as
`default` when Jellybean has none. A card names its network in `shared_network` (none = `default`).
Bridged mode joins the LAN.

## The privileged step

`vmnet_apply(desired)` builds one shell script (in `jellybean-core`, pure and tested). Then it runs:

```
osascript -e 'on run argv' -e 'do shell script (item 1 of argv) with prompt (item 2 of argv) with administrator privileges' -e 'end run' <script> <prompt>
```

The script and the prompt are passed as **arguments**, so AppleScript never sees them as code.
The script is not written to a temp file, so nobody can swap it between writing and running.
Every value in the script is a fixed path, a validated interface name (`[A-Za-z0-9]{1,15}`), or the
Homebrew binary path, which is shell-quoted. The script:

1. copies the binary in with `install -o root -g wheel -m 0755` (skipped if nothing is wanted);
2. `launchctl bootout` and deletes every `dev.jellybean.vmnet.*` daemon not in `desired`;
3. for each wanted daemon, writes its plist, then `bootout` (so a new binary is picked up) and
   `bootstrap system …`;
4. with nothing wanted, also deletes the folder: this is **Remove all**.

Cancelling the dialog (osascript error -128) is reported as "cancelled", not as a failure.

## Status (no root)

- Installed daemons: the `dev.jellybean.vmnet.*.plist` names in `/Library/LaunchDaemons`.
- Running: the socket accepts a connection.
- Binary: the copy's `--version`, and the Homebrew one, if any.
- Interfaces that can be bridged: `vmnet_copy_shared_interface_list()` (vmnet.framework works
  without root and returns only interfaces vmnet can bridge now, e.g. just `en0`). Friendly names
  come from `networksetup -listallhardwareports`, and the IPv4 address from `ifconfig`.

`vmnet::detect` looks at Jellybean's sockets first, then still at Homebrew's (`brew services`),
so a setup made before M10 keeps working.

## Security notes

- Any local user in `staff` can connect a VM to these networks. Homebrew's service allows the same.
- The daemons parse frames from guests as root. That is socket_vmnet's design and the reason it is
  a small, separate process. QEMU itself stays unprivileged.
- Removing everything: Preferences → Network → **Remove all**, which runs step 2 and 4 above.
