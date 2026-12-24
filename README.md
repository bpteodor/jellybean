# Jellybean

A desktop virtual machine manager for macOS, built on top of [QEMU](https://www.qemu.org/).
Run **ARM (AArch64)** and **x86_64** guests side by side: on an Apple Silicon Mac, ARM guests run at
near-native speed with Apple's Hypervisor framework, and x86 guests run under emulation.

> **Status:** version 0.1.0, macOS only. See [`PLAN.md`](PLAN.md) for milestones and progress.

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
   - [Watching a VM's CPU and memory](#watching-a-vms-cpu-and-memory)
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
- QEMU 8.2 or later, from [Homebrew](https://brew.sh). Jellybean does not ship its own QEMU.
  On a Mac without Homebrew, install it first with the command on brew.sh, then:
  ```sh
  brew install qemu
  ```
  If QEMU is missing when Jellybean starts, the home page shows a setup checklist with these
  commands.
- Optional, for Windows 11 guests: `brew install swtpm`

## Install

1. Install QEMU with Homebrew (see [Requirements](#requirements)).
2. Open `Jellybean_0.1.0_aarch64.dmg` and drag **Jellybean** onto **Applications**. There is no
   download page yet: you get the DMG from whoever built it, or make one yourself with
   `scripts/build-dmg.sh` (see [Building the app and DMG](#building-the-app-and-dmg)). The DMG is
   for Apple Silicon. On an Intel Mac, run the same script there to get an x86_64 DMG.
3. Open Jellybean from Applications. The app is not signed with an Apple Developer ID yet, so
   macOS blocks the first launch of a downloaded copy:
   - Click **Done** (on macOS 13–14: **Cancel**) in the warning.
   - Open **System Settings → Privacy & Security**, find "Jellybean was blocked…" and click
     **Open Anyway**.
   - Confirm with your password or Touch ID.

   You only do this once.
4. If QEMU or its firmware is missing, the home page shows a setup checklist with the command to
   run. When everything is ticked, click **Create your first VM**.
   [Trying it with a small Linux](#trying-it-with-a-small-linux) walks through a first VM.

To uninstall, quit Jellybean and drag it from Applications to the Trash. Your VMs stay in
`~/Library/Application Support/Jellybean/VMs` (see [Where VMs are stored](#where-vms-are-stored));
delete that folder too if you don't need them.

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
scripts/check.sh     # run all formatters, linters and tests (Rust, UI, end to end)
```

### Building the app and DMG

```sh
scripts/build-dmg.sh
```

This builds the release app and a disk image. It writes them to
`target/release/bundle/macos/Jellybean.app` and
`target/release/bundle/dmg/Jellybean_<version>_<arch>.dmg`, then checks the app's signature.
It takes a few minutes the first time.
The version comes from `Cargo.toml` (`[workspace.package] version`). `package.json` must carry the
same one, and a test checks that.

The app is signed **ad hoc**, not with a Developer ID, so macOS does not recognise the developer.
The first time you open a downloaded copy:

1. Open it, and click **Done** (on macOS 13–14: **Cancel**) when macOS says it can't verify it.
2. Open **System Settings → Privacy & Security**, find "Jellybean was blocked…" and click
   **Open Anyway**.

A build you made yourself opens directly. QEMU is not inside the app: install it with Homebrew
(see [Requirements](#requirements)).

With an Apple Developer ID you can build a signed, notarised DMG instead. Use
`scripts/sign-notarize.sh`; its header explains the one-time keychain setup. Release builds have
not been signed this way yet.

Other useful commands:

| Command | What it does |
|---|---|
| `npm run lint` | ESLint + Prettier check for the UI |
| `npm run format` / `npm run format:rust` | Format UI / Rust code |
| `npm run typecheck` | Type-check the UI with `vue-tsc` |
| `npm test` | UI tests (Vitest) |
| `npm run screenshots` | Regenerate the README screenshots in `docs/img/` (production UI build, fake backend, sample VMs) |
| `npm run e2e` | UI end-to-end tests in WebKit (Playwright, with a fake backend); the first time run `npx playwright install webkit` |
| `cargo test --workspace` | Rust tests |
| `UPDATE_BINDINGS=1 cargo test -p jellybean bindings` | Regenerate `ui/src/bindings.ts` after changing IPC commands or types (a debug run of the app also does this) |

Project layout: `crates/jellybean-core` (VM model and host detection), `crates/jellybean-qmp`
(QMP client), `src-tauri` (the app and its IPC commands), `ui` (the Vue 3 front end), `e2e`
(end-to-end tests).

---

## Using Jellybean

### The main window

![The Jellybean main window: VM list on the left, the selected VM's page on the right](docs/img/main-window.png)

<sub>Screenshot with sample VMs (`npm run screenshots` regenerates it). The sidebar is always dark;
the rest follows your macOS light/dark setting.</sub>

- **Sidebar** — every VM in your library with its OS mark, a colour-coded architecture tag
  (**ARM** terracotta, **x86** brown), its state and a status dot (green running, ochre paused or
  busy, red crashed). A bundle whose `vm.toml` can't be read shows **Can't open**; hover over it for
  the reason.
  - **Search** — type part of a name, an OS (`linux`, `windows`, `bsd`) or an architecture
    (`arm`, `aarch64`, `x86`, `amd64`); every word must match. **Esc** clears the field.
  - **Sort** — the arrows button next to the search field: by **Name**, **Last used** (the last
    start, newest first) or **Status** (running first). Jellybean remembers your choice.
  - **Right-click** a VM for **Start**, **Shut Down**, **Pause**/**Resume**, **Open Console**,
    **Edit Settings…**, **Clone…**, **Attach ISO…**, **Import Disk…**, **Export…**, **Show in Finder** and **Move to
    Trash…** (**Remove from Jellybean…** for a VM [added from another folder](#exporting-and-importing-vms)).
    Actions that don't fit the VM's state are greyed out.
  - **Keyboard** — click the list (or press **↓** in the search field), then **↑**/**↓** move the
    selection, **Return** starts the selected VM and **⌫** asks to move it to the Trash.
  - Drag the sidebar's right edge to make it wider or narrower (double-click the edge to reset).
    In a window narrower than 700 px the sidebar hides; the sidebar button at the top left of the
    toolbar shows it again (**Esc** hides it). **View → Toggle Sidebar** (⌃⌘S) hides and shows it
    in any window.
  - At the bottom: **Preferences** (see [Preferences](#preferences)) and **About this host**.
- **Toolbar** — the selected VM's name, and **New VM** (+, see [Creating a VM](#creating-a-vm)),
  **Import** (the open box: **Import Exported VM…** and **Add Existing VM…**, see
  [Exporting and importing VMs](#exporting-and-importing-vms)), **Start** (▷), **Shut down** (□) and
  **Settings** (the sliders; only for a stopped VM, see
  [Changing VM settings](#changing-vm-settings)).
- **Menu bar** — **File** (New VM…, Import Exported VM…, Add Existing VM…), **VM** (Start, Shut Down, Pause,
  Resume, Open Console, Settings — for the selected VM, or for the VM of the focused console
  window), **View** (Command Palette, Toggle Sidebar, full screen) and **Help** (Keyboard Shortcuts,
  About this Host). See [Keyboard shortcuts](#keyboard-shortcuts).
- **Command palette** — press **⌘K** and type: a VM's name opens its page, *start debian* or
  *shut ubu* runs that action, and *new*, *import*, *prefs* reach the rest. **↑**/**↓** choose,
  **Return** runs, **Esc** closes.
- **VM page** — select a VM to see it:
  - a dark band with the OS mark and a status line such as `> running · native · hvf`, then the
    VM's name, its state and, while it runs, **Native · HVF** or **Emulated · TCG**;
  - the big round **Start** / **Shut down** button, and **Pause**/**Resume**, **Reset** and
    **Force stop** under the name — or **Settings** while the VM is stopped;
  - the **Overview** tab: a **Specifications** card (architecture and machine, CPU cores, memory,
    network and port forwards, firmware, and each drive with its size and how much of it is used),
    an **Activity** card while the VM runs (see
    [Watching a VM's CPU and memory](#watching-a-vms-cpu-and-memory)) and a **Notes** field;
  - the **Settings** tab (see [Changing VM settings](#changing-vm-settings));
  - the **Snapshots** tab (see [Snapshots](#snapshots));
  - the **Serial** tab: the guest's serial console, live (see below);
  - the **Screen** tab: the VM's screen, renewed every 5 seconds while it runs. Click it (or
    **Open Console**) to open the [console](#using-the-console). After the VM stops its last
    picture stays, dimmed. A VM without a screen (Settings → Display → **Screen over VNC** off)
    says it runs headless;
  - the **Logs** tab: QEMU's log of each start, newest first (pick an older one from the list).
    Warnings are marked in yellow and errors in red, with their count; **Warnings and errors
    only** hides the rest. **Copy Diagnostics** copies a report for a bug: the Jellybean and macOS
    versions, QEMU and its accelerators and firmware, the VM's `vm.toml` and the end of its newest
    log. The arrow button opens the log in the Console app.
- **Speed badge** — the **Native** / **Emulated** badge on the Specifications card says whether the
  VM uses the Mac's hypervisor (fast) or QEMU's emulator (several times slower). Hover over it for
  the reason. On an Apple Silicon Mac, ARM VMs are Native and x86 VMs are Emulated.
- **Notes** — anything you want to remember about the VM. It is saved to the VM's `vm.toml` a moment
  after you stop typing (the card shows *Saved*), also while the VM runs.
- **No VMs yet** — the main pane shows **Create your first VM**, and below it anything optional
  that is not installed yet (`swtpm`, for Windows 11) with its install command.
- **Setup** — if QEMU is missing or too old, or its UEFI firmware is missing, the main pane shows
  a checklist instead: **QEMU**, **UEFI firmware** and **swtpm (optional)**, each *Ready* or with
  the command that fixes it (`brew install qemu`, `brew upgrade qemu`, `brew reinstall qemu`,
  `brew install swtpm`) and a **Copy** button. Run the commands in Terminal, then click **Check
  again**.

### Check your host

Click **About this host** at the bottom of the sidebar. The dialog shows:

- **QEMU** — the version found and where `qemu-system-aarch64`, `qemu-system-x86_64` and `qemu-img` live.
  Jellybean looks in your `PATH`, then `/opt/homebrew/bin`, then `/usr/local/bin`.
- **ARM (AArch64) guests / x86_64 guests** — the accelerators each QEMU binary offers (e.g. `hvf`, `tcg`)
  and whether that architecture runs **Native** (on the hypervisor, fast) or **Emulated** (QEMU's TCG
  emulator, slower). On an Apple Silicon Mac, ARM is Native and x86 is Emulated.
- **UEFI firmware** — the `edk2-*.fd` files QEMU ships with; a missing file is shown as a warning.
  The Secure Boot files are optional: *optional (Secure Boot), not found* only means VMs of that
  architecture can't use Secure Boot (Homebrew's QEMU has it for x86 only).
- **Optional tools** — where `swtpm` (the software TPM for Windows 11 VMs) is, or the command to
  install it: `brew install swtpm`.
- **Resources** — CPU count, memory, and free disk space where VMs will be stored.

If QEMU is not installed (or is older than 8.2), the dialog shows the command to fix it —
`brew install qemu` on macOS — with a **Copy** button. Run it in Terminal, then click **Check again**.

To use a QEMU from another folder, choose it in **Preferences → QEMU** (see
[Preferences](#preferences)). For a single run you can also set `JELLYBEAN_QEMU_DIR` to the folder
holding the `qemu-system-*` binaries, e.g. `JELLYBEAN_QEMU_DIR=/path/to/qemu/bin npm run tauri dev`;
it wins over the Preferences setting.

### Creating a VM

**New VM** (the + button in the toolbar, or **Create your first VM**) opens the setup assistant. The
list on the left shows the steps; **Next** stays greyed out until the current step is complete, and
**Back** — or a click on an earlier step — goes back.

1. **Virtualize or emulate** — **Virtualize** runs a VM of your Mac's own architecture (ARM on Apple
   Silicon) on the hypervisor, at near-native speed. **Emulate** runs the other architecture (x86_64)
   with QEMU's emulator: it works, but several times slower.
2. **Operating system** — **Linux**, **Windows** or **Other**. Jellybean fills in cores, memory,
   devices and the disk size that suit it. For Windows it reminds you to keep the *virtio-win*
   drivers ISO at hand.
3. **Boot media** — **Installer or live ISO** (**Choose ISO…**), **Existing disk image** (a `.qcow2`,
   `.img`, `.vmdk`, `.vdi` or `.vhdx` from another VM: it is copied into the new VM, the original is
   left untouched), or **Nothing for now**. x86 VMs also offer **Firmware**: UEFI, or BIOS for older
   systems.
4. **CPU & memory** — two sliders, limited to your Mac's cores and 80 % of its memory; a
   *recommended* mark shows the preset's values.
5. **Storage** — the size of the new disk (64 GB unless the OS asks for more; quick picks from 32 to
   256 GB). The disk only takes the space the guest writes, and Jellybean checks there is room for
   it. With an existing disk image this step just says no new disk is made.
6. **Shared folder** (optional) — a folder on your Mac, read-only if you like. The guest mounts it by
   the tag `share` (see [Shared folders](#shared-folders)). **Next** skips the step.
7. **Summary** — the **Name** (suggested, e.g. *Linux ARM*), an **Icon**, and everything you chose,
   each with **Change** to go back to it. Click **Create**.

While the VM is made, a progress bar shows how far it is (copying a large disk image takes a
while). If something fails, the reason appears in the assistant, nothing is left behind, and you can
change your answers and try again. When it is done, the new VM opens and Jellybean offers to
**Start now**.

**Cancel** or **Esc** closes the assistant; once you have chosen something it asks
*Discard this VM?* first. Creating a VM needs `qemu-img` (part of QEMU): it makes the disk and the
UEFI variables file.

To add an existing disk image to a VM later, right-click the VM → **Import Disk…** and choose the
file. It is copied into the VM as a new qcow2 disk; the original file is left untouched. The bottom
of the sidebar shows the copy's progress.

### Starting, pausing and stopping a VM

Select the VM in the sidebar. A VM with a screen (Settings → Display → **Screen over VNC**, on for
new VMs) shows it in its own [console window](#using-the-console); every VM also has its serial
console in the **Serial** tab.

- **Attach an ISO** — right-click the VM → **Attach ISO…** and choose an installer or live ISO. It
  goes into the VM's CD drive (a drive is added if the VM has none). Only possible while the VM is
  stopped; the Specifications card lists it under Drives.
- **Start** — click the round **Start** button, the toolbar's ▷, or press **Return** in the sidebar.
  The state goes *Starting…* → *Running*, followed by **Native · HVF** or **Emulated · TCG**, and
  the VM's console window opens.
- **Serial** — open the **Serial** tab. It shows the console output live, follows new output and
  stops following while you are scrolled up. **Clear** empties it. A Linux live ISO shows its boot
  messages there and ends with a `login:` prompt.
- **Pause** / **Resume** — freezes the VM in memory and continues it.
- **Reset** — restarts the VM at once, like a reset button (asks first).
- **Shut down** — the round button (now a square), the toolbar's □, or right-click → **Shut Down**.
  It presses the guest's virtual power button and waits up to the shutdown timeout (60 seconds unless changed in **Preferences → Behaviour**). If the guest doesn't power
  off in time, a message says so and **Force stop** turns red.
- **Force stop** — ends QEMU at once, like pulling the plug (asks first). Unsaved data in the guest is
  lost.

While a VM runs, its settings (name included) can't be changed, and **Edit Settings…**,
**Clone…**, **Attach ISO…**, **Import Disk…**, **Export…** and **Move to Trash…** are greyed out. Notes can still
be edited.

If QEMU ends on its own with an error, or is killed (for example from Activity Monitor), the VM shows
**Crashed**, and its page shows a red panel with the exit code (or "killed by a signal") and the last
lines of the QEMU log. **Open full log** opens the whole log in your text viewer; **Copy** copies the
excerpt. **Start** runs the VM again.

**Quitting with VMs running** (⌘Q, or closing the window) warns you first:
- **Keep Running** (the default) — quits and leaves the VMs running in the background. The next time
  Jellybean opens, it reconnects to them and shows them as running.
- **Shut Down** — shuts every VM down as above (each is force-stopped if it isn't off within the shutdown timeout),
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
tab: Alpine prints `localhost login:` after a few seconds. The console window shows the same prompt
on the guest's screen; log in as `root` (no password) there, or in its **Terminal** tab.

`scripts/e2e.sh` boots both ISOs headless without the UI and checks that `login:` appears on the serial
console (ARM on the hypervisor, x86_64 under TCG; it takes under a minute on an Apple Silicon Mac).

### Using the console

Every VM with a screen has a console window: the guest's screen at full size, with your mouse and
keyboard. **Starting a VM opens it.** To open it again, right-click the VM → **Open Console**, or
click the picture on the VM page's **Screen** tab. The window is titled *“<name> — Jellybean”*, and its
title bar has the architecture's colour (terracotta for ARM, brown for x86).

While the guest boots you see *Connecting…*; if the connection drops (for example when the guest
switches its display driver), the console reconnects by itself. A stopped VM's console window
says so and has a **Start** button.

**Toolbar** (on the title bar, from left to right):

| Button | What it does |
|---|---|
| **Screen** / **Terminal** | Switch between the guest's screen and its serial terminal (see below). |
| Power | **Shut Down**, **Reset**, or **Force Stop…** (asks first). |
| Pause / Resume | Freezes the VM and continues it. |
| ⌃⌥⌦ | Sends Ctrl+Alt+Del. |
| Keyboard | **Send keys**: combinations the Mac would catch itself, see below. |
| Disc | **Choose Disc Image…** / **Eject** for each CD drive; the disc's name (or *No disc*) shows next to it. |
| Camera | **Save screenshot…**: saves the screen as a PNG wherever you choose. |
| Pointer | **Capture mouse**, see below. |
| `1280×720` | The guest's current screen resolution. |
| Fit / 1:1 / Full screen | Scaling, see below. |
| Sliders | Brings the main window forward on the VM's **Settings** tab. |

**Scaling** — remembered for each VM:

- **Fit to window** (default) — the screen is scaled to the window. The guest is also asked to
  switch to the window's size: Linux with the VirtIO GPU display (the default for new VMs) follows
  as you resize the window. Its text console can't grow beyond the size it booted with, and a
  desktop can. With *ramfb* or *Standard VGA*, the guest keeps its resolution and is only scaled.
- **1:1** — one guest pixel per screen pixel. A screen larger than the window gets scroll bars.
- **Full screen** — the window goes full screen. The title bar hides; move the pointer to the top
  edge to show it. Leave with the same button or the green window button.

**Mouse** — the pointer works without capturing: the guest's pointer follows yours. This is a
USB tablet in the guest, so moving out of the window just works. Some guests and games want a
captured mouse: click **Capture mouse**. Your pointer disappears and moves only the guest's
pointer. Press **⌃⌥** (Control and Option together) to release it; the toolbar shows that while it
is captured.

**Keyboard** — keys are sent as *physical* keys, so the guest's own keyboard layout decides what
they type. Set the layout inside the guest to match your keyboard: in Alpine run
`setup-keymap de de` (German) or `setup-keymap us us`; Debian's installer asks for it. The
⌘ key is the guest's Windows/Super key. **Send keys** (the keyboard button) types combinations
the Mac would handle itself: Ctrl+Alt+Del, Ctrl+Alt+Backspace, Ctrl+Alt+F1 … F7 (Linux text
consoles), Alt+Tab, Alt+F4, Ctrl+Esc, the Windows key and Print Screen.

**Clipboard** — text copied in the guest lands on the Mac clipboard. Text you copied on the Mac
goes to the guest when the console window comes to the front. This needs the SPICE agent in the
guest, running in its desktop session:

```sh
# Debian / Ubuntu
sudo apt install spice-vdagent
# Fedora
sudo dnf install spice-vdagent
# Alpine (with a desktop)
apk add spice-vdagent && rc-update add spice-vdagentd && rc-service spice-vdagentd start
```

Log out and back in (or reboot) after installing. Only text is shared, not files or images.

**Terminal** — the **Terminal** tab is the guest's first serial port as an interactive terminal:
the same output as the main window's **Serial** tab, and you can type into it, for example to log in
to Alpine as `root`. A VM without a screen opens on this tab. The terminal stays connected while
you look at the screen.

**Closing the console** of a running VM asks:
- **Keep Running** (the default) — closes the window; the VM goes on in the background.
- **Shut Down** — presses the guest's power button and closes the window. The main window shows the
  VM's state.
- **Cancel** — keeps the window open.

### Changing VM settings

![The Settings tab of a VM: sections on the left, the System section with CPU cores, memory, acceleration, machine type and CPU model on the right](docs/img/vm-settings.png)

Each VM's settings are the **Settings** tab of its page, between **Overview** and **Snapshots**.
**Settings** under the VM's name, the toolbar's **Settings** button and right-click → **Edit
Settings…** open that tab; the console window's sliders button brings the main window forward on it.
When the VM changes elsewhere (for example **Attach ISO…**), the tab shows the change as long as you
have no unsaved edits.

- **General** — the name (renaming also renames the VM's folder), the operating system, the
  **Icon**, and **Notes**. The architecture is fixed once the VM exists.
- **System** — CPU cores and memory (sliders up to your Mac's cores and 80 % of its memory; a
  warning appears if a VM made on a bigger Mac asks for more), **Acceleration** (**Automatic** uses
  the hypervisor when it can; **Hypervisor only** refuses to start without it; **Always emulate**
  uses TCG), the QEMU **Machine type** and the **CPU model** (*Best available* is the Mac's own CPU
  with the hypervisor; emulated x86 VMs get a lean x86-64-v2 CPU, the fastest to emulate;
  *Every feature (max)* emulates all of them, for guests that need newer instructions).
- **Boot** — **Firmware** (UEFI, or BIOS for x86 VMs); **Security**: **Secure Boot** (UEFI only, and
  only where QEMU has the firmware for it) and **TPM 2.0** (a software TPM, needs `swtpm`); and the
  **Boot order**: drag the drives, or use the arrows. The VM tries them from the top; empty drives
  are skipped.
- **Drives** — each drive's interface (disks: VirtIO, NVMe, SATA, USB; CD drives: SATA, USB, VirtIO
  SCSI; on x86 also **IDE (legacy)**, which needs the `pc` machine type, for DOS and other old
  systems) and size. For CD drives: **Choose ISO…**, **Eject**, add a **CD drive** or remove one.
  For disks: **New disk…** (a size and an interface), **Resize…** (disks only grow; enlarge the
  partition inside the guest afterwards) and remove (the disk's image goes to the Trash). Disk
  changes happen at once, so they need the VM stopped and no unsaved edits.
- **Display** — the display device (each with a short note on when to use it) and whether the
  screen is offered over VNC (for the console).
- **Network** — the VM's **network cards** (up to 8; **Add network card**, and the bin icon removes
  one). Each card has a network — **NAT**, **Shared (vmnet)** or **Bridged** (see
  [Networking](#networking-and-port-forwarding)) — a card model, a MAC address (**New address**
  makes another one) and, on a NAT card, **port forwards**: protocol, host port and guest port.
  Forwards listen on your Mac only (`127.0.0.1`), never on your network. Remove every card for a
  VM without network.
- **Sharing** — folders to share: path, the **tag** the guest mounts it by, and read-only, with
  the commands to mount them in the guest (see [Shared folders](#shared-folders)).
- **Advanced** — the exact **QEMU command line** the VM would start with, for the settings as
  edited (unsaved changes included), with **Copy**. It is only shown: Jellybean starts QEMU with
  these arguments directly, never through a shell.

Tabs with unsaved changes get a red dot (the page's **Settings** tab too, while you look at another
tab), and the bottom says *Unsaved changes*. **Save** (or **⌘S**) saves them, **Revert** drops them. Problems are explained next to the field — an empty name, a port
outside 1–65535, the same host port twice (on any card), two cards with the same MAC, an invalid tag — and **Save** waits until they are fixed.
Settings Jellybean can't use (for example more memory than allowed) are explained at the bottom
and nothing is saved. Unsaved changes are kept while you switch between the page's tabs; selecting
another VM (or going to another page) asks **Save**, **Don't Save** or **Cancel** first.

While the VM runs, everything is read-only except **Notes**, which you can still change and save;
the tab says why. Shut the VM down to change the rest.

### CDs and ISOs

To put an ISO in a stopped VM, right-click it → **Attach ISO…** (see
[Starting, pausing and stopping a VM](#starting-pausing-and-stopping-a-vm)), or use **Choose ISO…**
in Settings → Drives.

While the VM runs, use the **CD button** (the disc) in the [console](#using-the-console) toolbar:
**Choose Disc Image…** picks an ISO and puts it in the drive at once, **Eject** takes it out. With
more than one CD drive, the menu names each one. Next to the button the toolbar shows what is in the
drive, or *No disc*. The guest sees the disc change like on a real drive (on Linux, `mount
/dev/sr0 /mnt` or let the desktop mount it). Discs are always inserted read-only.

The change is saved with the VM, so the disc is still there after the next start. The VM page's
**Specifications** card shows each CD drive's disc as QEMU reports it, including *Tray open* when
the guest ejected it itself.

### Networking and port forwarding

A VM can have up to 8 **network cards** (Settings → Network → **Add network card**). Each one is a
separate network interface in the guest (`eth0`, `eth1`, … or `enp0s1`, `enp0s2`, … in Linux), in
the order of the list. New VMs get one NAT card. Each card uses one of three networks:

| Network | What the guest gets | Setup |
|---|---|---|
| **NAT** | Internet and your Mac, but nothing can connect in except through port forwards | None |
| **Shared (vmnet)** | Its own address on a private network your Mac can reach (`192.168.107.x`, or a subnet you choose) | Once per network, in Preferences → Network |
| **Bridged** | An address from your router, like any other computer on your Wi-Fi or Ethernet | Once per interface, in Preferences → Network |

For example, a NAT card plus a Bridged card gives a guest that is reachable on your LAN and also
has a private link to the Mac.

#### Port forwards (NAT)

To reach a service in a guest behind NAT, add a **port forward** to its NAT card, e.g. TCP, host
`2222` → guest `22`, then (with an SSH server running in the guest):

```sh
ssh -p 2222 user@localhost
```

- Forwards listen on your Mac only (`127.0.0.1`), never on your network.
- The VM page's **Specifications** card lists the networks (e.g. *NAT, Bridged (en0)*) and the
  forwards as `localhost:2222 → 22` (hover for the `ssh` command).
- If a host port is already taken — by another VM or another program — the VM doesn't start, and
  the message names the port. Change it in Settings → Network, or stop whatever uses it
  (`lsof -nP -iTCP:2222` shows who).
- A new card is VirtIO (fastest; Linux has the driver built in). Windows VMs and x86 *Other* VMs
  get Intel e1000e, which every guest knows.

#### Shared and Bridged networks

macOS lets only root (or apps with a special Apple entitlement) use its VM network (vmnet), so these
networks go through **socket_vmnet**, a small open-source helper (from the Lima project) that runs
as root. Jellybean sets it up for you, without Terminal:

The **?** next to *Virtual networks* explains NAT, Shared and Bridged when you hover it.

1. Open **Preferences → Network**. If socket_vmnet isn't there yet, click **Install socket_vmnet**.
   Jellybean runs `brew install socket_vmnet` for you, which takes about a minute and needs no
   password.
2. Under **Shared networks**, click **Add shared network**. The first one is called `default`:
   gateway `192.168.107.1`, mask `255.255.255.0`, DHCP up to `192.168.107.254`. Change any of them,
   or add more (`net2` on `192.168.108.x`, …). Each one is its own private network: guests on
   different shared networks don't see each other.
   - **Gateway** is your Mac's address on that network; guests get addresses from the next one up
     to **DHCP range ends at**.
   - The subnet must be private (`10.x`, `172.16–31.x`, `192.168.x`), the mask from /8 to /30, and
     networks must not overlap. A red line under the network says what's wrong.
3. Under **Bridged networks**, switch on **Bridged to Wi-Fi (en0)** if you want it (one switch per
   Mac interface; interfaces that aren't connected are greyed out).
4. Click **Apply changes** and type your password in the macOS dialog, once for all of them.

Each network then shows **Running**. The networks stay on, also after a restart, until you remove
them (bin icon or switch, then **Apply changes**) or click **Remove all…**.

Then pick **Shared (vmnet)** or **Bridged** for a card in Settings → Network. For Shared, choose the
network in **Shared network** (`default` unless you pick another). For Bridged, choose the Mac
interface in **Bridge to** (usually *Wi-Fi (en0)*). Port forwards don't apply: the guest has its
own address. Find it with `ip addr` in the guest, and SSH to it directly.

You can also skip steps 1–4 for `default` and bridged networks: a card whose network isn't set up
shows **Set up …** in Settings → Network. Starting a VM that needs a missing network asks **Set up
networking?**. Either way it's the same password dialog, then the VM starts. Other shared networks
are only made in Preferences → Network, since they need a subnet.

What gets installed (and **Remove all…** deletes again):

- a root-owned copy of socket_vmnet in `/Library/Application Support/Jellybean/vmnet/`. The daemons
  never run the Homebrew file, which an admin user could swap;
- one launch daemon per network: `/Library/LaunchDaemons/dev.jellybean.vmnet.shared.<name>.plist`
  and `dev.jellybean.vmnet.bridged.<interface>.plist`;
- their sockets in `/var/run/dev.jellybean.vmnet.*` (any account on the Mac may connect VMs) and
  logs in `/var/log/dev.jellybean.vmnet.*.log`.

A socket_vmnet you set up yourself with `sudo brew services start socket_vmnet` still works. Jellybean
uses its sockets when it has none of its own for that network (Homebrew's shared one counts as
`default`).

### Shared folders

Share a Mac folder with a Linux guest: Settings → **Sharing** → add the folder, give it a **tag**
(the name the guest mounts it by) and tick **Read-only** if the guest should not change it. The
folder is passed to the guest with virtio-9p on the next start.

The **How to mount in the guest** section of the Sharing tab shows the exact commands for each
folder, with **Copy** buttons. For a folder tagged `share`:

```sh
sudo mkdir -p /mnt/share && sudo mount -t 9p -o trans=virtio,version=9p2000.L,msize=524288 share /mnt/share
```

To mount it at every boot, add the line the app shows to `/etc/fstab`:

```text
share /mnt/share 9p trans=virtio,version=9p2000.L,msize=524288,nofail 0 0
```

- Files the guest creates belong to you on the Mac. Owners and permissions set in the guest
  (`chown`, `chmod`) are kept for the guest in extended attributes of the Mac files, so they don't
  change anything on the Mac.
- A read-only folder stays read-only even if the guest mounts it without `ro`.
- Each tag can be mounted once at a time in the guest.
- Windows guests have no driver for this kind of share; BSD and other guests may not either.
- While a shared folder is mounted, the running VM can't take a snapshot: unmount it first (see
  below).

### Snapshots

A snapshot keeps a VM's disks as they are now, so you can go back to that moment. Open the VM page's
**Snapshots** tab:

- **Take Snapshot…** — give it a name (Jellybean suggests one with the date and time). While the VM
  runs, the snapshot also keeps its memory and devices: the guest pauses for a moment while they are
  saved. While it is stopped, the snapshot keeps the disks only.
- The list shows every snapshot, newest first, with when it was taken and what it holds (*Disks
  only*, or *Disks + 1.2 GB memory*).
- **Restore** asks first, then:
  - on a running VM, it jumps back to that moment at once (only snapshots with memory);
  - on a stopped VM, the disks go back to that moment; if the snapshot holds memory, the next
    **Start** resumes the guest right where it was, instead of booting.

  Everything that changed since is lost, unless you take another snapshot first.
- **Delete** asks first and removes the snapshot; the VM itself doesn't change.

Snapshots are stored inside the VM's disk images (and its UEFI variables), so they travel with the
VM's folder and take disk space until you delete them. They need every writable disk in **qcow2**
format — the default for disks Jellybean creates. If a disk is raw (for example an imported `.img`),
the tab says which one and how to convert it; read-only disks and CDs don't count. A snapshot name
can't be only digits.

### Watching a VM's CPU and memory

While a VM runs, its **Overview** tab shows an **Activity** card: CPU use (as a share of the VM's
cores) and memory (what QEMU uses, against the memory given to the VM), each with a small chart of
the last two minutes. Hover over a running VM in the sidebar to see its CPU use as a bar.

### Cloning and deleting

- **Clone** — right-click a stopped VM → **Clone…**. Give the copy a name (Jellybean suggests a free
  one, like *Alpine copy*) and pick:
  - **Full copy** — copies every disk. The copy is independent of the original and takes as much
    space as its disks hold.
  - **Linked clone** — instant and small: the copy's disks only store what changes and read the rest
    from the original's disks. Don't start, change or delete the original afterwards, or the copy
    breaks.

  The copy gets its own network (MAC) address and keeps the original's boot entries; ISOs are
  shared, not copied. A progress bar shows the copy; when it is done, the copy opens.
- **Delete** — right-click a stopped VM → **Move to Trash…** (or select it and press **⌫**), then
  confirm. The dialog says what happens: the VM's folder with its disks goes to the macOS Trash (so
  you can still get it back from there), ISOs elsewhere stay, and any linked clones that read from
  its disks are named because they will stop working. A running VM can't be deleted; shut it down
  first.

### Installing Windows

Have a Windows 11 installer ISO ready (Microsoft's download page; ARM64 for Apple Silicon to run
it natively), and for Windows on ARM also the *virtio-win* drivers ISO (from the Fedora project's
virtio-win downloads).

1. Install the software TPM once: `brew install swtpm`. The **About this host** dialog shows
   whether it was found.
2. **New VM** → **Virtualize** (ARM) or **Emulate** (x86_64) → **Windows**.
3. **Boot media**: choose the Windows ISO. Under **Drivers ISO** choose the virtio-win ISO; it goes
   in a second CD drive.
4. Keep the suggested cores, memory (4 GB at least) and disk (64 GB at least), and **Create**.

What the Windows preset sets up:

- **TPM 2.0** — a software TPM per VM, its state kept in the VM's folder (`tpm/`). Windows 11
  setup requires one. A VM with a TPM doesn't start without `swtpm`; the error says how to
  install it.
- **Secure Boot** — on for x86 VMs. Homebrew's QEMU has no keys to enroll, so the firmware runs in
  *setup mode*: Secure Boot is there (Windows 11 setup accepts it) but not enforced. QEMU has no
  Secure Boot firmware for ARM, so ARM Windows VMs run without it, like most ARM PCs Windows
  supports. Both are toggles under Settings → Boot → **Security**.
- **Devices Windows has drivers for** — x86: SATA (AHCI) disk and CD, `e1000e` network card;
  ARM: NVMe disk, USB CD drive, `ramfb` screen. The ARM network card is VirtIO: install its driver
  from the virtio-win CD (or run setup offline; see below).

These last tips are general Windows practice, not yet tried in Jellybean (see
[`docs/compat.md`](docs/compat.md)): if setup insists on a network on ARM before the driver is in, press **Shift+F10** and run
`OOBE\BYPASSNRO`; the VM restarts setup with an *I don't have internet* option. Afterwards,
install the drivers from the virtio-win CD (`virtio-win-guest-tools.exe`).

Emulated x86 Windows works but is very slow (expect hours to install); use ARM Windows on Apple
Silicon.

### Choosing native vs emulated

On Apple Silicon, **ARM (AArch64) guests run natively** on the hypervisor: near the Mac's own
speed. **x86_64 guests are emulated** by QEMU's TCG, which translates every instruction: they
work, but expect CPU work to be several times slower, and graphical desktops sluggish.

- Most Linux distributions, FreeBSD and Windows 11 have ARM versions: use those when you can.
- Use x86 for software that only exists for x86, for old systems (DOS, 32-bit OSes) and for
  testing x86 builds. Servers and command-line tools are fine; installing a desktop takes a while.
- Each emulated core is a thread on the Mac, so several cores help when the guest runs several
  things at once; a single task (like booting) barely gets faster.

Measured numbers are in [`docs/performance.md`](docs/performance.md); guests tested on both
architectures, with install times, are in [`docs/compat.md`](docs/compat.md).

### Exporting and importing VMs

- **Export** — right-click a stopped VM → **Export…** and pick where to save it. The VM becomes one
  `<Name>.jellybean.tar.zst` file: its folder (settings, disks, UEFI variables, TPM state),
  compressed with zstd, without logs and run files. A linked clone is exported with full disks, so
  the file works on its own. Empty disk space takes no room, so the file is often much smaller than
  the disks (a 1.7 GB Debian VM exports to about 0.6 GB in a second). A progress bar shows the
  export; meanwhile the VM can't be started or deleted.
- **Import** — toolbar **Import** → **Import Exported VM…** (or **File → Import Exported VM…**,
  ⌘O), then pick a `.jellybean.tar.zst`. It is unpacked into your library and opens. Importing a
  VM the library already has (e.g. a second import of the same file) makes a copy with its own
  identity and network (MAC) address, named *… 2*. Jellybean refuses archives that hold anything
  but one exported VM.
- **Add an existing VM folder** — toolbar **Import** → **Add Existing VM…** (⇧⌘O) and choose a
  `.jellybean` folder stored anywhere, e.g. on an external disk. It stays where it is: Jellybean
  only remembers where it is and lists it with your other VMs. If the folder goes missing (the
  disk isn't connected), the VM shows as **Can't open** until it is back. Right-click →
  **Remove from Jellybean…** forgets it and leaves the folder alone. A folder that is already in
  the library, or a copy of a VM the library has, is refused.

### Preferences

Open them with **⌘,**, **Jellybean → Preferences…** or **Preferences** at the bottom of the sidebar.
Every change is saved at once (to `~/Library/Application Support/Jellybean/preferences.toml`).

- **General**
  - **Appearance** — **System** (follows macOS), **Light** or **Dark**.
  - **New virtual machines** — off: new VMs get each OS's suggested cores and memory. Turn on
    **Use my own cores and memory** to start every new VM with your numbers instead (Windows VMs
    still get at least 2 cores and 4 GB).
- **Behaviour**
  - **Quitting while VMs run** — **Ask each time**; **Shut them down** (each guest is asked to
    power off, then forced after the timeout); or **Keep them running** (they go on in the
    background, and Jellybean reconnects to them when it opens again).
  - **Shutdown timeout** — how long **Shut Down** waits for the guest before it offers **Force
    stop** (5–600 s, default 60).
  - **QEMU logs per VM** — how many logs (one per start) each VM keeps (1–100, default 5).
- **Library** — where VMs are stored. **Move…** moves every VM to another folder (the dialog says
  how many and how much); on the same disk that is instant, to another disk every VM is copied,
  then deleted here, with a progress bar. If anything fails, everything stays where it was.
  **Move back to the default folder** returns to `~/Library/Application Support/Jellybean/VMs`.
  Shut every VM down first.
- **QEMU** — **Automatic** looks in your `PATH`, then `/opt/homebrew/bin` and `/usr/local/bin`.
  **Choose…** picks a folder with the `qemu-system-*` binaries instead; the tab shows the version
  found there. **Use automatic** goes back.
- **Network** — shared networks (name, gateway, mask, DHCP range end) and one Bridged network per
  Mac interface, with **Install socket_vmnet**, **Apply changes** (one password dialog), **Check
  again** and **Remove all…**. The **?** icon explains the three kinds of network.
  See [Shared and Bridged networks](#shared-and-bridged-networks).

### Keyboard shortcuts

**Help → Keyboard Shortcuts** (⌘/) shows this list in the app.

| Shortcut | Action |
|---|---|
| ⌘K | Command palette |
| ⌘N | New VM |
| ⌘O | Import an exported VM |
| ⇧⌘O | Add an existing VM folder |
| ⌘, | Preferences |
| ⌃⌘S | Show or hide the sidebar |
| ⌘/ | Keyboard shortcuts |
| ⌘R | Start the selected VM (in a console window: its VM) |
| ⇧⌘R | Shut it down |
| ⌥⌘P / ⌥⌘R | Pause / Resume |
| ⇧⌘E | Open its console |
| ⌘I | Its settings |
| ↑ ↓, ↩, ⌫ | In the VM list: select, start, move to the Trash |
| ⌃⌥ | Release the mouse and keyboard captured by a console |
| ⌃⌘F | Full screen |
| ⌘W | Close the window |
| ⌘Q | Quit |

Everything works from the keyboard: **Tab** moves between controls (the focused one has a red
ring), arrow keys move within tabs, choice cards and menus, and **Esc** closes dialogs, menus and
the palette.

---

## Where VMs are stored

Each VM is one folder (a *bundle*) in `~/Library/Application Support/Jellybean/VMs/`, or in the
folder chosen in **Preferences → Library**. The folder is created the first time Jellybean starts.
VMs added with **Add Existing VM…** stay in their own folders.

```
My Debian.jellybean/
├── vm.toml          # VM configuration (readable text)
├── disks/           # disk images (qcow2), e.g. disk0.qcow2
├── efi/vars.qcow2   # UEFI variables (boot entries) for UEFI VMs
├── logs/            # QEMU output, one qemu-<date>-<time>.log per start (newest 5 kept;
│                    #   Preferences → Behaviour)
├── tpm/             # software TPM state (VMs with TPM 2.0)
└── run/             # while it runs: qemu.pid, qmp.sock, serial.sock, console.json (screen ports),
                     #   swtpm.sock/.pid with a TPM;
                     # kept after it stops: serial.log of the last boot, thumb.png (last screen)
```

- The folder name is the VM's name. Characters that can't be in a file name (`/`, `:` and similar)
  become `-`. If the name is taken, ` 2`, ` 3`, … is added.
- Renaming a VM renames its folder.
- Disk paths in `vm.toml` are relative to the bundle, so you can move or back up a bundle as a whole.
- `vm.toml` is saved atomically: a crash never leaves a half-written file. You can read it in any text
  editor. If you edit it by hand, keep it valid TOML: a bundle that can't be read is listed in the
  sidebar as **Can't open**, with the error as its tooltip.

## Troubleshooting

- **The main pane shows a setup checklist** — QEMU or its firmware is missing, or QEMU is too
  old. Run the command shown (**Copy** puts it on the clipboard), then **Check again**. A QEMU
  that isn't in `PATH` or Homebrew: **Preferences → QEMU → Choose…**.
- **A VM doesn't start or crashes** — the VM page shows the error, and a crash panel shows QEMU's
  last lines with **Open full log**. The **Logs** tab has every recent start with warnings and errors
  marked. For a bug report, **Copy Diagnostics** in the Logs tab and paste it.
- **"The … network is not set up on this Mac" / "does not answer"** — a card uses Shared or
  Bridged networking. Open **Preferences → Network**: switch the network on, or, if it shows **Not
  answering**, click **Check again** (an interface that was unplugged comes back when it is
  connected). See [Shared and Bridged networks](#shared-and-bridged-networks). Or give the card
  **NAT** in Settings → Network.
- **The password dialog was cancelled** — nothing was changed; click **Apply changes** again.
- **"This VM has a TPM, but swtpm was not found"** — `brew install swtpm`, then start it again.
- **x86 guest is very slow** — expected on Apple Silicon: x86 is emulated (see
  [Choosing native vs emulated](#choosing-native-vs-emulated)). Give it more cores and memory, or
  use the ARM version of the OS.
- **A VM shows "Can't open"** — its `vm.toml` can't be read (hover for the reason), or, for a VM
  added from another folder, that folder is missing (connect the disk, or **Remove from
  Jellybean…**).
- **The mouse is stuck in the console** — press **⌃⌥** (Control and Option) to release it.
- **Quit asks about running VMs** — choose **Keep Running** or **Shut Down**, or set what quitting
  does in **Preferences → Behaviour**.
