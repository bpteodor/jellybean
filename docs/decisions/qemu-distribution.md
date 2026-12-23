# Decision: how Jellybean gets QEMU

Status: **decided 2026-12-23: Homebrew QEMU for v0.1 (option C)**. M9.1.2 carried it out.

Today Jellybean finds QEMU on the host. It looks in the Preferences folder first, then a bundled
folder (empty for now), then `PATH`, `/opt/homebrew/bin` and `/usr/local/bin`. The UEFI firmware
comes from `<prefix>/share/qemu`. On first run, the setup checklist shows `brew install qemu` when
QEMU is missing. The question is whether the release `.dmg` should also ship its own QEMU.

## What was measured (this Mac, Homebrew QEMU 11.2.0, Apple Silicon)

| Item | Size |
|---|---|
| Whole Homebrew `qemu` keg (all 30 targets, tools, firmware for every arch) | 637 MB |
| `qemu-system-aarch64` + `qemu-system-x86_64` + `qemu-img` | 60 MB (9.6 MB gzipped) |
| Firmware we use (edk2 aarch64 code, x86_64 code + secure code, i386 vars) | 72 MB (6.3 MB gzipped; the aarch64 image is 64 MB of mostly padding) |
| Dynamic libraries those binaries pull from other kegs (glib, gnutls + nettle/p11-kit/libtasn1/libidn2/libunistring, gettext, pcre2, capstone, pixman, libslirp, libssh, libusb, zstd, jpeg-turbo, libpng, snappy, lzo, vde, dtc, ncurses) | about 40–60 MB uncompressed (estimate from the keg `lib/` sizes; not trimmed) |
| Option ROMs and the x86 BIOS/VGA blobs we would also need | a few MB |

Rough DMG cost of bundling: **+30–40 MB compressed**, about 150–200 MB installed.
The app without QEMU is a few MB.

Homebrew signs its `qemu-system-*` ad hoc with `com.apple.security.hypervisor`. That is why HVF
already works when Jellybean starts them as separate processes.

## Options

### A. Require Homebrew QEMU (what happens today)

- **Size:** the DMG stays small.
- **Updates:** users get QEMU fixes through `brew upgrade`, and Jellybean keeps no QEMU build.
  The minimum-version check (M8) warns when QEMU is too old.
- **Licence:** we distribute no GPL code, so there are no source-offer duties. Jellybean stays
  plain MIT.
- **Signing:** we sign and notarise only our own app. QEMU keeps Homebrew's ad hoc signature and
  entitlement. A notarised app may start it, because it is a separate executable outside our bundle.
- **Downsides:**
  - Setup takes one more step: install Homebrew, then `brew install qemu`. The setup checklist
    already guides this and has a Copy button.
  - A future `brew upgrade` could break a flag we use. Our real-QEMU tests and the version check
    lower that risk but do not remove it.
  - The M9 testable result ("clean user account, follow only the README") means the README must
    walk through installing Homebrew. On a Mac where Homebrew already exists, a second user
    account sees it.

### B. Bundle a trimmed QEMU in the app

Ship only the aarch64 and x86_64 system emulators, `qemu-img`, the firmware we use and their
libraries under `Jellybean.app/Contents/Resources/qemu/`. Detection already searches the bundled
folder before `PATH`.

- **Size:** +30–40 MB in the DMG.
- **Works out of the box,** and we choose a tested QEMU version.
- **Licence:** QEMU is GPL-2.0, and most of its libraries are LGPL (glib, gnutls, …). We start QEMU
  as a separate program through argv, so Jellybean's own code can stay MIT. But for every release
  we must:
  - ship the licence texts;
  - provide or offer the **exact corresponding source** of QEMU and each bundled library,
    including our build scripts and patches;
  - keep that source available for 3 years.
- **Build:** copying Homebrew's binaries is the quick route. Their dylib paths are absolute
  (`/opt/homebrew/opt/…`), so every library would need `install_name_tool` rewrites to
  `@rpath`, and the result would depend on the Homebrew versions on the build Mac. A
  reproducible route is to build QEMU from source with
  `--target-list=aarch64-softmmu,x86_64-softmmu` in a script. That is more work, and its
  dependencies need building too.
- **Signing:** every bundled binary and dylib needs our Developer ID signature, hardened runtime
  and the `com.apple.security.hypervisor` entitlement on the emulators, then notarisation. This
  needs the Apple Developer account from M9.2.4.
- **Updates:** QEMU security fixes reach users only through a new Jellybean release.
- **Other platforms (M9.3):** Linux users would use the distribution's QEMU anyway. Windows would
  need a separate bundle story.

### C. Ship A now, keep B open

Release v0.1 with option A. The bundled search slot and the Preferences override already exist,
so moving to B later changes no user data and no detection code. Revisit after v0.1 if the
Homebrew step turns out to hurt.

## Recommendation

**C (Homebrew for v0.1).** The setup checklist from M8 already handles the missing-QEMU case
well. Signing a bundled QEMU needs your Apple Developer account, which is still not set up
(M9.2.4). The GPL source-distribution duties are real, ongoing work for a small project. Option B
is worth doing once Jellybean has users who don't have Homebrew.

## What M9.1.2 does for each choice

- **A / C:**
  - README "Installation" lists Homebrew + `brew install qemu` as step 1 (and `brew install
    swtpm` for Windows 11).
  - The bundled search slot stays empty.
  - The checklist's wording is checked against a Mac without QEMU on `PATH`.
- **B:**
  - `scripts/bundle-qemu.sh` builds QEMU (two targets) with its libraries, relocates them to
    `@rpath` and copies the firmware.
  - Tauri `bundle.resources` adds the result.
  - `SearchPaths.bundled` points at `Resources/qemu/bin`.
  - Signing covers the nested binaries, and the release ships `THIRD-PARTY-LICENSES` plus a source
    tarball.

## Your decision

- [x] A / C: require Homebrew QEMU for v0.1 (chosen by the user)
- [ ] B: bundle QEMU in the app

## Hypervisor entitlement (M9.2.3)

macOS checks `com.apple.security.hypervisor` on the process that creates the VM, which is
`qemu-system-*`, not Jellybean. Homebrew's emulators carry that entitlement in their ad hoc
signature:

```sh
codesign -d --entitlements - "$(brew --prefix qemu)/bin/qemu-system-aarch64"
```

Jellybean.app itself needs **no entitlements**. It is not sandboxed, and a child process gets
its own entitlements, not the parent's.

Checked on 2026-12-23 outside the dev setup. The `boot_alpine` test binary was signed the same
way as the release app (`codesign -s - -o runtime`, no entitlements). It started Homebrew QEMU
11.2.0 with `accel=hvf` and the Alpine aarch64 ISO reached `login:` in 11 s. The release
`Jellybean.app` from `scripts/build-dmg.sh` also launches. A VM started by clicking in that app
is step 3 of the M9 review.

If QEMU is ever bundled (option B), each `qemu-system-*` must be re-signed with our identity, the
hardened runtime and an entitlements file containing `com.apple.security.hypervisor`.
