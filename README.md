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
   - [The main window](#the-main-window)
   - [Check your host](#check-your-host)
   - [Creating a VM](#creating-a-vm)
   - [Starting, pausing and stopping a VM](#starting-pausing-and-stopping-a-vm)
   - [Trying it with a small Linux](#trying-it-with-a-small-linux)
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

### The main window

![The Jellybean main window: VM list on the left, the selected VM's page on the right](docs/img/main-window.png)

<sub>Screenshot with sample VMs. The sidebar is always dark; the rest follows your macOS light/dark
setting.</sub>

- **Sidebar** — every VM in your library with its OS mark, a colour-coded architecture tag
  (**ARM** terracotta, **x86** brown), its state and a status dot (green running, ochre paused or
  busy, red crashed). A bundle whose `vm.toml` can't be read shows **Can't open**; hover over it for
  the reason.
  - **Search** — type part of a name, an OS (`linux`, `windows`, `bsd`) or an architecture
    (`arm`, `aarch64`, `x86`, `amd64`); every word must match. **Esc** clears the field.
  - **Sort** — the arrows button next to the search field: by **Name**, **Last used** (the last
    start, newest first) or **Status** (running first). Jellybean remembers your choice.
  - **Right-click** a VM for **Start**, **Shut Down**, **Pause**/**Resume**, **Edit Settings…**,
    **Attach ISO…**, **Import Disk…**, **Show in Finder** and **Move to Trash…**. Actions that don't
    fit the VM's state are greyed out. *Clone…* stays greyed out until M4.
  - **Keyboard** — click the list (or press **↓** in the search field), then **↑**/**↓** move the
    selection, **Return** starts the selected VM and **⌫** asks to move it to the Trash.
  - Drag the sidebar's right edge to make it wider or narrower (double-click the edge to reset).
    In a window narrower than 700 px the sidebar hides; the sidebar button at the top left of the
    toolbar shows it again.
- **Toolbar** — the selected VM's name, and **New VM** (+), **Start** (▷), **Shut down** (□) and
  **Settings** (the sliders; only for a stopped VM, see [Changing VM settings](#changing-vm-settings)).
- **VM page** — select a VM to see it:
  - the **screen area** — for now a dark band with the OS mark and a status line such as
    `> running · native · hvf` (the dashed line moves while the VM runs; the live screen comes with
    the console in M5) — then the VM's name, its state and, while it runs, **Native · HVF** or
    **Emulated · TCG**;
  - the big round **Start** / **Shut down** button, and **Pause**/**Resume**, **Reset** and
    **Force stop** under the name — or **Settings** while the VM is stopped;
  - the **Overview** tab: a **Specifications** card (architecture and machine, CPU cores, memory,
    network, firmware, and each drive with its size and how much of it is used) and a **Notes**
    field;
  - the **Serial** tab: the guest's serial console, live (see below).
- **Speed badge** — the **Native** / **Emulated** badge on the Specifications card says whether the
  VM uses the Mac's hypervisor (fast) or QEMU's emulator (several times slower). Hover over it for
  the reason. On an Apple Silicon Mac, ARM VMs are Native and x86 VMs are Emulated.
- **Notes** — anything you want to remember about the VM. It is saved to the VM's `vm.toml` a moment
  after you stop typing (the card shows *Saved*), also while the VM runs.
- **No VMs yet** — the main pane shows **Create your first VM**. If QEMU is missing or too old, it
  shows the steps to install it instead, with a **Copy** button for the command and **Check again**.

### Check your host

Click **About this host** at the bottom of the sidebar. The dialog shows:

- **QEMU** — the version found and where `qemu-system-aarch64`, `qemu-system-x86_64` and `qemu-img` live.
  Jellybean looks in your `PATH`, then `/opt/homebrew/bin`, then `/usr/local/bin`.
- **ARM (AArch64) guests / x86_64 guests** — the accelerators each QEMU binary offers (e.g. `hvf`, `tcg`)
  and whether that architecture runs **Native** (on the hypervisor, fast) or **Emulated** (QEMU's TCG
  emulator, slower). On an Apple Silicon Mac, ARM is Native and x86 is Emulated.
- **UEFI firmware** — the `edk2-*.fd` files QEMU ships with; a missing file is shown as a warning.
- **Resources** — CPU count, memory, and free disk space where VMs will be stored.

If QEMU is not installed (or is older than 8.2), the dialog shows the command to fix it —
`brew install qemu` on macOS — with a **Copy** button. Run it in Terminal, then click **Check again**.

To use a QEMU from another folder, start the app with `JELLYBEAN_QEMU_DIR` set to the folder holding
the `qemu-system-*` binaries, e.g. `JELLYBEAN_QEMU_DIR=/path/to/qemu/bin npm run tauri dev`
(a Preferences setting replaces this in M8).

### Creating a VM

Until the setup assistant arrives (M4), **New VM** (the + button in the toolbar, or **Create your
first VM**) opens a short form:

1. Enter a **Name**, pick the **Architecture** (ARM or x86_64) and the **Operating system** (Linux,
   Windows or Other). CPU cores, memory and the new disk's size are filled in from a preset for that
   choice; change them if you like. A disk size of `0` creates the VM without a disk.
2. Click **Create**. The new VM opens in the main window.

Jellybean refuses settings the host can't provide: more cores than your Mac has, or more than 80 %
of its memory. Creating a VM needs `qemu-img` (part of QEMU): it makes the disk and the UEFI
variables file.

To use an existing disk image, right-click the VM → **Import Disk…** and choose the file (`.qcow2`,
`.img`/`.raw`, `.vmdk`, `.vdi`, …). It is copied into the VM as a new qcow2 disk; the original file
is left untouched. The bottom of the sidebar shows the copy's progress.

> 🚧 Planned for M4 — the setup assistant:
>
> 1. Click **New VM** (⌘N).
> 2. Choose **Virtualize** (same architecture as your Mac — fast) or **Emulate** (the other architecture — slower).
> 3. Pick the operating system: Linux, Windows or Other.
> 4. Choose an installer ISO, or import an existing disk image.
> 5. Set CPU cores and memory (the sliders show recommended values).
> 6. Choose a disk size (default 64 GiB; the disk only uses the space it needs).
> 7. Optionally pick a folder to share with the guest.
> 8. Review the summary, give the VM a name, and click **Create**.

### Starting, pausing and stopping a VM

Select the VM in the sidebar. VMs run *headless* for now: there is no screen yet (M5), but you can
watch the guest's serial console in the **Serial** tab.

- **Attach an ISO** — right-click the VM → **Attach ISO…** and choose an installer or live ISO. It
  goes into the VM's CD drive (a drive is added if the VM has none). Only possible while the VM is
  stopped; the Specifications card lists it under Drives.
- **Start** — click the round **Start** button, the toolbar's ▷, or press **Return** in the sidebar.
  The state goes *Starting…* → *Running*, followed by **Native · HVF** or **Emulated · TCG**.
- **Serial** — open the **Serial** tab. It shows the console output live, follows new output and
  stops following while you are scrolled up. **Clear** empties it. A Linux live ISO shows its boot
  messages there and ends with a `login:` prompt.
- **Pause** / **Resume** — freezes the VM in memory and continues it.
- **Reset** — restarts the VM at once, like a reset button (asks first).
- **Shut down** — the round button (now a square), the toolbar's □, or right-click → **Shut Down**.
  It presses the guest's virtual power button and waits up to 60 seconds. If the guest doesn't power
  off in time, a message says so and **Force stop** turns red.
- **Force stop** — ends QEMU at once, like pulling the plug (asks first). Unsaved data in the guest is
  lost.

While a VM runs, its settings (name included) can't be changed, and **Edit Settings…**,
**Attach ISO…**, **Import Disk…** and **Move to Trash…** are greyed out. Notes can still be edited.

If QEMU ends on its own with an error, or is killed (for example from Activity Monitor), the VM shows
**Crashed**, and its page shows a red panel with the exit code (or "killed by a signal") and the last
lines of the QEMU log. **Open full log** opens the whole log in your text viewer; **Copy** copies the
excerpt. **Start** runs the VM again.

**Quitting with VMs running** (⌘Q, or closing the window) warns you first:
- **Keep Running** (the default) — quits and leaves the VMs running in the background. The next time
  Jellybean opens, it reconnects to them and shows them as running.
- **Shut Down** — shuts every VM down as above (each is force-stopped if it isn't off after 60 s),
  then quits.
- **Cancel** — stays open.

### Trying it with a small Linux

Download the Alpine Linux "virt" ISOs (about 180 MB in total):

```sh
scripts/fetch-test-images.sh
```

They go to `~/.cache/jellybean-test/` (checksums verified), linked as `alpine-virt-aarch64.iso` and
`alpine-virt-x86_64.iso`. Create a Linux VM of either architecture, right-click it →
**Attach ISO…** and choose the matching file (in the file dialog, press **⇧⌘.** to show hidden
folders such as `~/.cache`, or **⇧⌘G** and type the path), click **Start** and open the **Serial**
tab: Alpine prints `localhost login:` after a few seconds. Typing in the serial view comes with the
console (M5).

`scripts/e2e.sh` boots both ISOs headless without the UI and checks that `login:` appears on the serial
console (ARM on the hypervisor, x86_64 under TCG; it takes under a minute on an Apple Silicon Mac).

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

A VM's settings can be changed while it is **not started** (stopped or crashed). Open them with
**Settings** on the VM page, the toolbar's **Settings** button, or right-click → **Edit Settings…**:

- **General** — the name (renaming also renames the VM's folder) and the operating system. The
  architecture is fixed once the VM exists.
- **System** — CPU cores (up to the number your Mac has), memory (up to 80 % of your Mac's),
  firmware (UEFI, or BIOS for x86 VMs), acceleration (**Automatic** uses the hypervisor when it
  can; **Hypervisor only** refuses to start without it; **Always emulate** uses TCG), and the QEMU
  machine type and CPU model.
- **Drives** — the interface of each disk and CD drive (VirtIO, NVMe, SATA, USB), and **Eject** for
  a CD. Add disks and ISOs from the context menu (**Import Disk…**, **Attach ISO…**).
- **Display** — the display device, and whether the screen is offered over VNC (for the console).
- **Network** — **Shared (NAT)** or **No network**, and the network card model. The MAC address is
  shown and stays the same.

![The settings dialog of a stopped VM, System tab](docs/img/vm-settings.png)

Click **Save**. Settings Jellybean can't use (for example more memory than allowed) are explained in
the dialog and nothing is saved. While the VM runs, the dialog is read-only and says why; shut the
VM down first.

> 🚧 Planned for M4 — a full settings window per VM with Boot (order), Sharing and Advanced tabs
> (extra QEMU arguments and the exact QEMU command line), adding/removing/resizing disks, port
> forwarding and a choice of icon.

### CDs and ISOs

To put an ISO in a stopped VM, right-click it → **Attach ISO…** (see
[Starting, pausing and stopping a VM](#starting-pausing-and-stopping-a-vm)).

> 🚧 Planned for M6 — use the CD button in the console toolbar or on the VM page to eject the current
> ISO or insert another one, even while the VM is running.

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

- **Delete** — right-click a stopped VM → **Move to Trash…** (or select it and press **⌫**), then
  confirm. The VM's folder goes to the macOS Trash, so you can still get it back from there. A
  running VM can't be deleted; shut it down first.

> 🚧 Planned for M4 — **Clone** (right-click → Clone): *full copy* (independent) or *linked clone*
> (shares the original disk, uses less space; the original must stay).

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
is created the first time Jellybean starts.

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
  editor. If you edit it by hand, keep it valid TOML: a bundle that can't be read is listed in the
  sidebar as **Can't open**, with the error as its tooltip.

## Troubleshooting

> 🚧 Planned for M8

- **"QEMU not found"** — install it with `brew install qemu`, or set its path in Preferences.
- **VM crashes on start** — open the log from the crash panel; **Copy diagnostics** collects
  everything needed for a bug report.
- **x86 guest is very slow** — expected on Apple Silicon (emulation); give it more cores and memory.
