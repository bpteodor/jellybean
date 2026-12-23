# Does the guest follow the console window's size? (M5.4.2)

**Short answer: yes, for VirtIO GPU displays.** QEMU's VNC server accepts the RFB
`SetDesktopSize` message (ExtendedDesktopSize extension) and passes the size to the display
device. A Linux guest with the `virtio_gpu` driver changes its mode to match, even on the plain
text console with no guest agent. `ramfb` (and, from the QEMU source, standard VGA) refuses.

noVNC sends `SetDesktopSize` itself when `resizeSession` is on and the server offers
ExtendedDesktopSize, so the console only has to turn that on.

## How it was tested

QEMU 11.2.0 (Homebrew) on an Apple Silicon Mac. Alpine `alpine-virt-3.25.1-aarch64.iso` booted
under HVF to the `login:` prompt, with `-vnc 127.0.0.1:43,websocket=127.0.0.1:47343,password=on`
and the password set through QMP `set_password`, the same way Jellybean starts VMs.

[`resize-probe.mjs`](resize-probe.mjs) is a minimal RFB client in Node that talks to the
WebSocket like noVNC does. It uses noVNC's DES code for the password, asks for the
`ExtendedDesktopSize` pseudo-encoding, sends `SetDesktopSize(w, h)` and prints what the server
says back. After each request, QMP `screendump` showed the guest's actual framebuffer size.

```sh
node docs/research/resize-probe.mjs <websocket-port> <password> <width> <height>
```

## Results

| Display device | Boot size | Requested | Server reply | Guest screen afterwards |
|---|---|---|---|---|
| `virtio-gpu-pci` | 1280×800 | 1280×720 | status 4 ("forwarded"), then a server ExtendedDesktopSize 1280×720 | 1280×720 |
| `virtio-gpu-pci` | — | 1000×700 | forwarded | 1000×700 |
| `virtio-gpu-pci` | — | 1920×1080 | forwarded | **1280×768**: the Linux console's framebuffer cannot grow past its boot size, so the driver picks the largest mode that fits |
| `virtio-gpu-pci` | — | 640×480 | forwarded | 640×480 |
| `ramfb` | 800×600 | 1024×600 | status 3 ("invalid screen layout") | unchanged 800×600 |

Notes:

- The reply comes in two steps: QEMU answers the request at once with status 4, then sends a
  normal ExtendedDesktopSize update when the guest has switched modes (well under a second here).
  noVNC handles both.
- On a graphical desktop (GNOME, KDE, Xorg or Wayland on `virtio_gpu`), the compositor applies
  the new preferred mode. Sizes above the boot size are fine there, because the limit above comes
  from the text console's fbdev emulation, not from the device. Not tested here: the test ISO has
  no desktop.
- x86: `virtio-vga` is the same VirtIO GPU with a VGA front end and uses the same resize path, so
  it should behave like `virtio-gpu-pci`. Standard `VGA` and `ramfb` have a fixed mode chosen by
  the guest, so QEMU refuses the request. The x86 case was **not** tested in this run.
- Windows guests need the VirtIO GPU driver (virtio-win) for this, which is M7's job.

## Decision for M5.4.3

Turn on noVNC's `resizeSession` while the console is in "Fit to window" mode. With VirtIO GPU
the guest takes the window's size (up to what it can do) and noVNC's scaling covers any
difference. With ramfb or VGA the request is refused and the screen is just scaled, as before.
The toolbar also shows the guest's current resolution, so the user can see what happened.
