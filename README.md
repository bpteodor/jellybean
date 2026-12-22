# Jellybean

A desktop virtual machine manager for macOS, built on top of [QEMU](https://www.qemu.org/).
Run **ARM (AArch64)** and **x86_64** guests side by side: on an Apple Silicon Mac, ARM guests run at
near-native speed with Apple's Hypervisor framework, and x86 guests run under emulation.

> **Status:** in development — see [`PLAN.md`](PLAN.md) for milestones and progress.
> Sections marked 🚧 describe features that are planned but not built yet.

---

## Contents

1. [Requirements](#requirements)
2. [Install](#install)
3. [Build from source](#build-from-source)
4. [Using Jellybean](#using-jellybean)
   - [Check your host](#check-your-host)
   - [Managing VMs (preview)](#managing-vms-preview)
   - [Starting and stopping VMs (preview)](#starting-and-stopping-vms-preview)
   - [The main window](#the-main-window)
   - [Creating a VM](#creating-a-vm)
   - [Starting, pausing and stopping a VM](#starting-pausing-and-stopping-a-vm)
   - [Using the console](#using-the-console)
   - [Changing VM settings](#changing-vm-settings)
   - [CDs and ISOs](#cds-and-isos)
   - [Networking and port forwarding](#networking-and-port-forwarding)
   - [Shared folders](#shared-folders)
   - [Snapshots](#snapshots)
   - [Cloning and deleting](#cloning-and-deleting)
   - [Installing Windows](#installing-windows)
   - [Choosing native vs emulated](#choosing-native-vs-emulated)
   - [Exporting and importing VMs](#exporting-and-importing-vms)
   - [Preferences](#preferences)
   - [Keyboard shortcuts](#keyboard-shortcuts)
5. [Where VMs are stored](#where-vms-are-stored)
6. [Troubleshooting](#troubleshooting)

---

## Requirements

- macOS 13 or later (Apple Silicon recommended; Intel Macs work too)
- QEMU 8.2 or later:
  ```sh
  brew install qemu
  ```
- Optional, for Windows 11 guests: `brew install swtpm`

## Install

> 🚧 Planned for M9 — a signed `.dmg` download. Until then, build from source.

## Build from source

Prerequisites:

- Rust 1.95 or later (stable, via [`rustup`](https://rustup.rs)) with `rustfmt` and `clippy`
- Node.js 22.12 or later (or 24+) and npm
- Xcode Command Line Tools (`xcode-select --install`)
- QEMU (see [Requirements](#requirements)) — the app starts without it, but can only show install steps

From the repository root:

```sh
npm install          # install UI and build-tool dependencies
npm run tauri dev    # build and open Jellybean in development mode
scripts/check.sh     # run all formatters, linters and tests (Rust and UI)
```

Other useful commands:

| Command | What it does |
|---|---|
| `npm run lint` | ESLint + Prettier check for the UI |
| `npm run format` / `npm run format:rust` | Format UI / Rust code |
| `npm run typecheck` | Type-check the UI with `vue-tsc` |
| `npm test` | UI tests (Vitest) |
| `cargo test --workspace` | Rust tests |
| `UPDATE_BINDINGS=1 cargo test -p jellybean bindings` | Regenerate `ui/src/bindings.ts` after changing IPC commands or types (a debug run of the app also does this) |

Project layout: `crates/jellybean-core` (VM model and host detection), `crates/jellybean-qmp`
(QMP client), `src-tauri` (the app and its IPC commands), `ui` (the Vue 3 front end).

---

## Using Jellybean

### Check your host

Click **Host** in the bar at the top of the window. The page shows:

- **QEMU** — the version found and where `qemu-system-aarch64`, `qemu-system-x86_64` and `qemu-img` live.
  Jellybean looks in your `PATH`, then `/opt/homebrew/bin`, then `/usr/local/bin`.
- **ARM (AArch64) guests / x86_64 guests** — the accelerators each QEMU binary offers (e.g. `hvf`, `tcg`)
  and whether that architecture runs **Native** (on the hypervisor, fast) or **Emulated** (QEMU's TCG
  emulator, slower). On an Apple Silicon Mac, ARM is Native and x86 is Emulated.
- **UEFI firmware** — the `edk2-*.fd` files QEMU ships with; a missing file is shown as a warning.
- **Resources** — CPU count, memory, and free disk space where VMs will be stored.

If QEMU is not installed (or is older than 8.2), the page shows the command to fix it —
`brew install qemu` on macOS — with a **Copy** button. Run it in Terminal, then click **Refresh**.

To use a QEMU from another folder, start the app with `JELLYBEAN_QEMU_DIR` set to the folder holding
the `qemu-system-*` binaries, e.g. `JELLYBEAN_QEMU_DIR=/path/to/qemu/bin npm run tauri dev`
(a Preferences setting replaces this in M8).

### Managing VMs (preview)

Until the real main window arrives (M3), click **Library** in the bar at the top. This is a plain
preview page, but everything on it works on real VM bundles:

- **The table** lists every VM in your library: name, architecture (ARM / x86_64), OS, cores, memory
  and the total size of its disks. A bundle whose `vm.toml` can't be read is still listed, with the
  reason. **Refresh** reads the library folder again.
- **New VM** — enter a name, pick the architecture and the OS (Linux, Windows or Other). Cores, memory
  and disk size are filled in from a preset for that choice and can be changed. Click **Create**.
  A disk size of `0` creates the VM without a disk. Jellybean refuses settings the host can't
  provide: more cores than your Mac has, or more than 80 % of its memory.
  Creating a VM needs `qemu-img` (part of QEMU): it makes the disk and the UEFI variables file.
- **Edit** — change the name, cores and memory in place, then **Save** (or **Cancel**).
- **Import disk…** — choose an existing disk image (`.qcow2`, `.img`/`.raw`, `.vmdk`, `.vdi`, …).
  It is copied into the VM as a new qcow2 disk; the original file is left untouched. A progress bar
  shows how far the copy is.
- **Show in Finder** — opens the VM's bundle folder in Finder.
- **Delete** — click it, then **Move to Trash?** to confirm. The bundle goes to the Trash, so you can
  still get it back from there.

VMs can be started from this page too: see the next section.

### Starting and stopping VMs (preview)

The **Library** page also has debug controls for running VMs. The real controls arrive with the
main window (M3). VMs run *headless* for now: there is no screen yet (M5), but you can watch the
guest's serial console.

1. **Attach ISO…** — choose an installer or live ISO. It goes into the VM's CD drive (a drive is
   added if the VM has none). Only possible while the VM is stopped.
2. **Start** — launches QEMU. The **State** column goes *Starting* → *Running*, and shows how
   the VM runs: **Native · HVF** (hypervisor, fast) or **Emulated · TCG** (slower). Hover over it
   to see why.
3. **Serial** — opens a live view of the guest's serial console above the table. It follows new
   output and stops following when you scroll up. **Clear** empties it. **Close** hides it.
   A Linux live ISO shows its boot messages there and ends with a `login:` prompt.
4. **Pause** / **Resume** — freezes the VM in memory and continues it.
5. **Shut down** — presses the guest's virtual power button and waits up to 60 seconds. If the
   guest doesn't power off in time, a message says so and **Force stop** turns red.
6. **Force stop** — ends QEMU at once (it's asked to quit and killed if it is still there after
   5 seconds). Unsaved data in the guest is lost.

While a VM runs, **Edit**, **Import disk…** and **Delete** are disabled, and its settings can't be
changed.

If QEMU ends on its own with an error, or is killed (for example from Activity Monitor), the VM shows
**Crashed**, with the exit code and the last 30 lines of the QEMU log under its row. **Start** runs it
again.

**Quitting with VMs running** asks what to do:
- **Shut Down** — shuts every VM down as above (each is force-stopped if it isn't off after 60 s),
  then quits.
- **Keep Running** — quits and leaves the VMs running in the background. The next time Jellybean
  opens, it reconnects to them and shows them as running.
- **Cancel** — stays open.

#### Test ISOs

To try it with a small Linux, download the Alpine Linux "virt" ISOs (about 180 MB in total):

```sh
scripts/fetch-test-images.sh
```

They go to `~/.cache/jellybean-test/` (checksums verified), linked as `alpine-virt-aarch64.iso` and
`alpine-virt-x86_64.iso`. Create a Linux VM of either architecture, **Attach ISO…** the matching file,
**Start**, and open **Serial**: Alpine prints `localhost login:` after a few seconds (log in as
`root`, no password; typing in the serial panel comes later).

`scripts/e2e.sh` boots both ISOs headless without the UI and checks that `login:` appears on the serial
console (ARM on the hypervisor, x86_64 under TCG; it takes under a minute on an Apple Silicon Mac).

### The main window

> 🚧 Planned for M3

- **Sidebar** — all your VMs, with an OS icon, a colour-coded architecture badge (ARM / x86) and a
  status dot. Type in the search field to filter; right-click a VM for its actions.
- **Detail page** — a live thumbnail of the screen, the big **Start** button, and the VM's specs.
  The **Native / Emulated** badge tells you whether the VM uses the hypervisor (fast) or emulation (slower).
- **Toolbar** — New VM, Start, Stop, Settings.

### Creating a VM

> 🚧 Planned for M4

1. Click **New VM** (⌘N).
2. Choose **Virtualize** (same architecture as your Mac — fast) or **Emulate** (the other architecture — slower).
3. Pick the operating system: Linux, Windows or Other.
4. Choose an installer ISO, or import an existing disk image.
5. Set CPU cores and memory (the sliders show recommended values).
6. Choose a disk size (default 64 GiB; the disk only uses the space it needs).
7. Optionally pick a folder to share with the guest.
8. Review the summary, give the VM a name, and click **Create**.

### Starting, pausing and stopping a VM

> 🚧 Planned for M3

- **Start**: click the round Start button, or press Enter on a selected VM.
- **Pause / Resume**: freezes the VM in memory and continues it later.
- **Shut down**: asks the guest OS to power off (like pressing the power button).
- **Force stop**: ends the VM immediately — unsaved guest data may be lost.
- If a VM crashes, the detail page shows the error and the last lines of the QEMU log.

### Using the console

> 🚧 Planned for M5

Starting a VM opens its console window.

- **Scaling**: Fit to window, 1:1, or Fullscreen (toolbar).
- **Mouse**: works without capture by default. In capture mode, press **⌃⌥** to release the mouse.
- **Special keys**: use the keyboard menu to send Ctrl+Alt+Del and combinations macOS would catch.
- **Clipboard**: install `spice-vdagent` in a Linux guest to copy and paste text between host and guest.
- **Serial**: the Serial tab shows a text terminal connected to the guest's serial port.
- Closing the console asks whether to keep the VM running in the background or shut it down.

### Changing VM settings

> 🚧 Planned for M4

Select a VM and click **Settings**. Tabs: General, System, Boot, Drives, Display, Network, Sharing,
Advanced. Hardware settings can only be changed while the VM is stopped. **Advanced** shows the exact
QEMU command line Jellybean will run, and lets you add extra QEMU arguments.

### CDs and ISOs

> 🚧 Planned for M6

Use the CD button in the console toolbar or on the detail page to eject the current ISO or insert
another one, even while the VM is running.

### Networking and port forwarding

> 🚧 Planned for M6

By default a VM uses **NAT**: it can reach the internet and your Mac, but nothing can connect into it.
To reach a guest service, add a **port forward** in Settings → Network, e.g. host `2222` → guest `22`, then:

```sh
ssh -p 2222 user@localhost
```

### Shared folders

> 🚧 Planned for M6

Add a folder in Settings → Sharing. Inside a Linux guest, mount it with the command shown in the app, for example:

```sh
sudo mount -t 9p -o trans=virtio,version=9p2000.L share /mnt/share
```

### Snapshots

> 🚧 Planned for M6

A snapshot saves the full state of a VM so you can go back to it later. On the detail page, use
**Take snapshot**, then **Restore** or **Delete** in the snapshot list. Snapshots need all disks in
qcow2 format (the default for disks Jellybean creates).

### Cloning and deleting

> 🚧 Planned for M4

- **Clone** (right-click → Clone): *full copy* (independent) or *linked clone* (shares the original
  disk, uses less space; the original must stay).
- **Delete** moves the VM to the macOS Trash, so you can still recover it.

### Installing Windows

> 🚧 Planned for M7

Choose **Windows** in the wizard. Jellybean adds a virtual TPM and Secure Boot (needs `swtpm`).
For Windows on ARM, attach the virtio-win drivers ISO when the wizard offers it.
See [`docs/compat.md`](docs/compat.md) for tested guests.

### Choosing native vs emulated

> 🚧 Planned for M7

On Apple Silicon, ARM guests run natively and are fast. x86 guests are emulated: they work, but expect
them to be several times slower — fine for servers and tools, slow for desktop use.

### Exporting and importing VMs

> 🚧 Planned for M8

**File → Export** saves a stopped VM as a single `.jellybean.tar.zst` file. **File → Import** brings it back,
on this Mac or another one. **File → Add existing VM…** registers a `.jellybean` folder stored anywhere.

### Preferences

> 🚧 Planned for M8

QEMU location, VM library location, default CPU and memory, theme, and what happens to running VMs
when you quit Jellybean.

### Keyboard shortcuts

> 🚧 Planned for M8

| Shortcut | Action |
|---|---|
| ⌘K | Command palette |
| ⌘N | New VM |
| ⌘R | Start selected VM |
| ⌃⌥ | Release captured mouse |

---

## Where VMs are stored

Each VM is one folder (a *bundle*) in `~/Library/Application Support/Jellybean/VMs/`. The folder
is created the first time you open the Library page.

```
My Debian.jellybean/
├── vm.toml          # VM configuration (readable text)
├── disks/           # disk images (qcow2), e.g. disk0.qcow2
├── efi/vars.qcow2   # UEFI variables (boot entries) for UEFI VMs
├── logs/            # QEMU output, one qemu-<date>-<time>.log per start (newest 5 kept)
└── run/             # qemu.pid and qmp.sock while it runs; serial.log of the last boot
```

- The folder name is the VM's name. Characters that can't be in a file name (`/`, `:` and similar)
  become `-`. If the name is taken, ` 2`, ` 3`, … is added.
- Renaming a VM renames its folder.
- Disk paths in `vm.toml` are relative to the bundle, so you can move or back up a bundle as a whole.
- `vm.toml` is saved atomically: a crash never leaves a half-written file. You can read it in any text
  editor. If you edit it by hand, keep it valid TOML: a bundle that can't be read shows its error on
  the Library page.

## Troubleshooting

> 🚧 Planned for M8

- **"QEMU not found"** — install it with `brew install qemu`, or set its path in Preferences.
- **VM crashes on start** — open the log from the crash panel; **Copy diagnostics** collects
  everything needed for a bug report.
- **x86 guest is very slow** — expected on Apple Silicon (emulation); give it more cores and memory.
