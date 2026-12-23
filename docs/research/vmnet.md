# vmnet on macOS: what shared / bridged networking needs

Research for M6.2.3 (2026-12-23). Host: macOS 27.3 on Apple Silicon, Homebrew QEMU 11.2.0.

## Goal

Today Jellybean gives guests QEMU user-mode NAT (slirp): no setup, but the guest has no address
the Mac or the LAN can reach (only port forwards). "Shared" (a NAT network where the Mac can reach
the guest by IP) and "bridged" (the guest on the LAN) need Apple's `vmnet.framework`.

## What QEMU offers

`qemu-system-aarch64 -machine virt -netdev help` lists `vmnet-host`, `vmnet-shared` and
`vmnet-bridged` (the native backend since QEMU 7.1), plus `stream` / `dgram` / `socket`.

## Finding 1: the native backends need root (or a restricted entitlement)

Run as a normal user (uid 501), both fail at start-up:

```
$ qemu-system-aarch64 -machine virt -nodefaults -display none -S \
    -netdev vmnet-shared,id=n0 -device virtio-net-pci,netdev=n0
qemu-system-aarch64: -netdev vmnet-shared,id=n0: cannot create vmnet interface: general failure (possibly not enough privileges)
$ … -netdev vmnet-bridged,id=n0,ifname=en0 …
qemu-system-aarch64: -netdev vmnet-bridged,id=n0,ifname=en0: cannot create vmnet interface: general failure (possibly not enough privileges)
```

Homebrew's QEMU is signed with `com.apple.security.hypervisor` only
(`codesign -d --entitlements - …/qemu-system-aarch64`). vmnet works for a process that is root,
or that carries **`com.apple.vm.networking`**. That entitlement is restricted: Apple grants it on
request to virtualization vendors in the paid developer program, and it is tied to a provisioning
profile ([Apple forums 656411](https://developer.apple.com/forums/thread/656411),
[FB8987131](https://openradar.appspot.com/FB8987131),
[QEMU issue 1364](https://gitlab.com/qemu-project/qemu/-/issues/1364)). Some reports say shared and
host mode don't need it. The test above shows that for this unsigned QEMU, shared mode fails too.

Options this rules out:

| Option | Why not |
|---|---|
| Run QEMU as root from the app (`sudo`, an authorization prompt, a setuid helper) | The whole emulator, which parses guest-controlled input, would run as root. Its pid file, sockets, logs and disk images would end up owned by root. Every start would need a password prompt. |
| Sign QEMU ourselves with `com.apple.vm.networking` | Jellybean uses the user's Homebrew QEMU, not a binary we ship. The entitlement needs Apple's approval and a provisioning profile. An ad-hoc signature with a restricted entitlement is killed at launch. |

## Finding 2: socket_vmnet works without root on Jellybean's side

[socket_vmnet](https://github.com/lima-vm/socket_vmnet) (Lima project,
`brew install socket_vmnet`, 1.2.2) is a small daemon that owns the vmnet interface and offers
it on a unix socket. Per its README:

- **The daemon runs as root**: "`socket_vmnet` itself has to run as the root, in most cases". It is
  started once with `sudo brew services start socket_vmnet`, which installs
  `/Library/LaunchDaemons/homebrew.mxcl.socket_vmnet.plist`.
- Shared mode is the default: gateway `192.168.105.1`, DHCP. Socket:
  `/opt/homebrew/var/run/socket_vmnet` (Apple Silicon; `/usr/local/var/run/…` on Intel).
- Bridged mode is a **separate daemon instance per host interface**, with its own launchd plist
  (`io.github.lima-vm.socket_vmnet.bridged.en0`) and socket
  (`…/var/run/socket_vmnet.bridged.en0`).
- QEMU itself runs as the user. The README connects it through `socket_vmnet_client`, which
  passes the connected socket as fd 3: `-netdev socket,id=net0,fd=3`.
- Caveats from the README: an `admin`-group user can replace the Homebrew binary that runs as
  root, and running it setuid is discouraged. Each VM needs a unique MAC. Jellybean's per-VM MAC
  already covers that.

**Connecting without the wrapper.** QEMU 7.2+ has `-netdev stream`, which can connect to a unix
socket directly:

```
-netdev stream,id=net0,server=off,addr.type=unix,addr.path=/opt/homebrew/var/run/socket_vmnet
```

Checked here: QEMU 11.2 accepts this and connects to a listening unix socket. The `stream`
netdev uses the same 4-byte length-prefixed frames as `-netdev socket`, which is the protocol
socket_vmnet serves through `socket_vmnet_client`. So no wrapper process is needed, and Jellybean
keeps starting QEMU with a plain argument vector. **Not verified end to end:** socket_vmnet is not
installed on this Mac, and installing it needs `sudo`, so no guest got a 192.168.105.x lease in
this research. The M6 review should cover that check.

## Recommendation for M6.2.4

Implement **"Shared (vmnet)" and "Bridged (vmnet)" through socket_vmnet**, behind an experimental
setting:

1. A new `NetworkMode` such as `socket_vmnet { socket }`, defaulting to the shared socket. Bridged
   is the same mode pointed at a `…bridged.<iface>` socket.
2. Args: `-netdev stream,id=net0,server=off,addr.type=unix,addr.path=<socket>` plus the existing
   NIC device with the VM's MAC. Port forwards don't apply: the guest has its own address.
3. Before starting, check the socket exists and accepts a connection. If not, show the one-time
   setup (`brew install socket_vmnet`, `sudo brew services start socket_vmnet`). Jellybean
   never runs `sudo` itself.
4. Host detection reports whether socket_vmnet's sockets are present, so Settings → Network can
   offer only modes that work.

Blocker for doing this in this session: the network mode is part of `config/` (`NetworkMode`,
validation, presets). This session's permission rules deny reading and editing
`crates/jellybean-core/src/config/**`, so M6.2.4 cannot change the config schema here.
