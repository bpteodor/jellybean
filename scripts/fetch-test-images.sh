#!/usr/bin/env bash
# Downloads the Alpine Linux "virt" ISOs (x86_64 and aarch64) used by the boot tests
# into ~/.cache/jellybean-test/, verified against Alpine's published SHA-256.
#
# Each ISO is also linked as alpine-virt-<arch>.iso, the name the tests look for.
# Already-downloaded ISOs with a matching checksum are kept. Never commit these files.
#
#   scripts/fetch-test-images.sh                 # latest stable release
#   ALPINE_BRANCH=v3.25 scripts/fetch-test-images.sh
#   JELLYBEAN_TEST_CACHE=/elsewhere scripts/fetch-test-images.sh
set -euo pipefail

BRANCH="${ALPINE_BRANCH:-latest-stable}"
MIRROR="${ALPINE_MIRROR:-https://dl-cdn.alpinelinux.org/alpine}"
CACHE="${JELLYBEAN_TEST_CACHE:-$HOME/.cache/jellybean-test}"
ARCHES=(x86_64 aarch64)

sha256() {
  if command -v sha256sum >/dev/null; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

# Prints "<iso file name> <sha256>" for the alpine-virt flavor of $1.
release_info() {
  curl -fsSL "$MIRROR/$BRANCH/releases/$1/latest-releases.yaml" | awk '
    /^-/ || /^  title:/ { if (virt && iso && sum) { print iso, sum; exit } virt = 0; iso = ""; sum = "" }
    $1 == "flavor:" { virt = ($2 == "alpine-virt") }
    $1 == "iso:" { iso = $2 }
    $1 == "sha256:" { sum = $2 }
    END { if (virt && iso && sum) print iso, sum }
  ' | head -n 1
}

mkdir -p "$CACHE"
for arch in "${ARCHES[@]}"; do
  read -r iso want < <(release_info "$arch") || true
  if [ -z "${iso:-}" ] || [ -z "${want:-}" ]; then
    echo "error: no alpine-virt ISO for $arch in $MIRROR/$BRANCH" >&2
    exit 1
  fi
  dest="$CACHE/$iso"
  if [ -f "$dest" ] && [ "$(sha256 "$dest")" = "$want" ]; then
    echo "ok       $iso (already downloaded)"
  else
    echo "fetching $iso"
    curl -fL --progress-bar -o "$dest.part" "$MIRROR/$BRANCH/releases/$arch/$iso"
    got="$(sha256 "$dest.part")"
    if [ "$got" != "$want" ]; then
      rm -f "$dest.part"
      echo "error: checksum mismatch for $iso (expected $want, got $got)" >&2
      exit 1
    fi
    mv "$dest.part" "$dest"
    echo "ok       $iso (sha256 verified)"
  fi
  ln -sf "$iso" "$CACHE/alpine-virt-$arch.iso"
done
echo "Test images are in $CACHE"
