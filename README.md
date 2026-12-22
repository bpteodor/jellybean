# Matryoshka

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
4. [Using Matryoshka](#using-matryoshka)
   - [Check your host](#check-your-host)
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

> 🚧 Planned for M0 — exact commands will be verified here.

Prerequisites: Rust (stable, via `rustup`), Node.js 20+, QEMU.

```sh
npm install          # install UI dependencies
npm run tauri dev    # run the app in development mode
scripts/check.sh     # run all linters and tests
```

---

## Using Matryoshka

### Check your host

> 🚧 Planned for M0

Open **About this host** to see which QEMU version Matryoshka found, which accelerators your Mac
offers (e.g. `hvf`), and which guest architecture runs **natively**. If QEMU is missing, the app
shows the command to install it.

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
QEMU command line Matryoshka will run, and lets you add extra QEMU arguments.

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
qcow2 format (the default for disks Matryoshka creates).

### Cloning and deleting

> 🚧 Planned for M4

- **Clone** (right-click → Clone): *full copy* (independent) or *linked clone* (shares the original
  disk, uses less space; the original must stay).
- **Delete** moves the VM to the macOS Trash, so you can still recover it.

### Installing Windows

> 🚧 Planned for M7

Choose **Windows** in the wizard. Matryoshka adds a virtual TPM and Secure Boot (needs `swtpm`).
For Windows on ARM, attach the virtio-win drivers ISO when the wizard offers it.
See [`docs/compat.md`](docs/compat.md) for tested guests.

### Choosing native vs emulated

> 🚧 Planned for M7

On Apple Silicon, ARM guests run natively and are fast. x86 guests are emulated: they work, but expect
them to be several times slower — fine for servers and tools, slow for desktop use.

### Exporting and importing VMs

> 🚧 Planned for M8

**File → Export** saves a stopped VM as a single `.matryoshka.tar.zst` file. **File → Import** brings it back,
on this Mac or another one. **File → Add existing VM…** registers a `.matryoshka` folder stored anywhere.

### Preferences

> 🚧 Planned for M8

QEMU location, VM library location, default CPU and memory, theme, and what happens to running VMs
when you quit Matryoshka.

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

> 🚧 Planned for M1

Each VM is one folder (a *bundle*) in `~/Library/Application Support/Matryoshka/VMs/`:

```
My Debian.matryoshka/
├── vm.toml      # VM configuration (readable text)
├── disks/       # disk images (qcow2)
├── efi/         # UEFI variables
├── logs/        # QEMU logs (last 5 runs)
└── run/         # runtime files while the VM is running
```

## Troubleshooting

> 🚧 Planned for M8

- **"QEMU not found"** — install it with `brew install qemu`, or set its path in Preferences.
- **VM crashes on start** — open the log from the crash panel; **Copy diagnostics** collects
  everything needed for a bug report.
- **x86 guest is very slow** — expected on Apple Silicon (emulation); give it more cores and memory.
