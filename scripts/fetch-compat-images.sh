#!/usr/bin/env bash
# Downloads the installer ISOs of the compatibility matrix (docs/compat.md) into
# ~/.cache/jellybean-test/compat/, each verified against the SHA-256 its project
# publishes. Large (Ubuntu Desktop alone is ~6 GB); already-verified files are kept.
# Never commit these files.
#
#   scripts/fetch-compat-images.sh                    # everything
#   scripts/fetch-compat-images.sh debian-arm64 freedos
#   scripts/fetch-compat-images.sh --list
#
# Windows ISOs are not downloaded: get them from Microsoft (see README, "Installing Windows").
set -euo pipefail

CACHE="${JELLYBEAN_TEST_CACHE:-$HOME/.cache/jellybean-test}/compat"
DEBIAN="https://cdimage.debian.org/debian-cd/current"
UBUNTU_VERSION="${UBUNTU_VERSION:-26.04.1}"
FREEBSD_VERSION="${FREEBSD_VERSION:-15.2}"
FREEDOS="https://www.ibiblio.org/pub/micro/pc-stuff/freedos/files/distributions/1.4"

IMAGES=(debian-arm64 debian-amd64 ubuntu-server-arm64 ubuntu-desktop-amd64 freebsd-arm64 freedos)

sha256() {
  if command -v sha256sum >/dev/null; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

# "<url> <sha256>" of the newest file matching regex $2 in the sum file at $1, whose
# lines look like "<sum> [*]<file>" or "SHA256 (<file>) = <sum>".
from_sums() {
  local sums="$1" pattern="$2" base
  base="$(dirname "$sums")"
  curl -fsSL "$sums" | awk -v re="$pattern" '
    /^SHA256 \(/ { f = $2; gsub(/[()]/, "", f); s = $4 }
    /^[0-9a-f]{64} / { s = $1; f = $2; sub(/^\*/, "", f) }
    f ~ re { print f, s }
  ' | sort | tail -n 1 | while read -r f s; do echo "$base/$f $s"; done
}

info() {
  case "$1" in
    debian-arm64) from_sums "$DEBIAN/arm64/iso-cd/SHA256SUMS" '^debian-[0-9.]+-arm64-netinst\.iso$' ;;
    debian-amd64) from_sums "$DEBIAN/amd64/iso-cd/SHA256SUMS" '^debian-[0-9.]+-amd64-netinst\.iso$' ;;
    ubuntu-server-arm64)
      from_sums "https://cdimage.ubuntu.com/releases/$UBUNTU_VERSION/release/SHA256SUMS" \
        "^ubuntu-$UBUNTU_VERSION-live-server-arm64\\.iso\$" ;;
    ubuntu-desktop-amd64)
      from_sums "https://releases.ubuntu.com/$UBUNTU_VERSION/SHA256SUMS" \
        "^ubuntu-$UBUNTU_VERSION-desktop-amd64\\.iso\$" ;;
    freebsd-arm64)
      from_sums "https://download.freebsd.org/releases/arm64/aarch64/ISO-IMAGES/$FREEBSD_VERSION/CHECKSUM.SHA256-FreeBSD-$FREEBSD_VERSION-RELEASE-arm64-aarch64" \
        "^FreeBSD-$FREEBSD_VERSION-RELEASE-arm64-aarch64-disc1\\.iso\$" ;;
    # verify.txt lists MD5 sums first, then SHA-256: keep the 64-digit ones.
    freedos) from_sums "$FREEDOS/verify.txt" '^FD14-LegacyCD\.zip$' ;;
    *) echo "unknown image: $1 (try --list)" >&2; return 1 ;;
  esac
}

if [ "${1:-}" = "--list" ]; then
  printf '%s\n' "${IMAGES[@]}"
  exit 0
fi
[ $# -gt 0 ] && IMAGES=("$@")

mkdir -p "$CACHE"
for name in "${IMAGES[@]}"; do
  read -r url want < <(info "$name") || true
  if [ -z "${url:-}" ] || [ -z "${want:-}" ]; then
    echo "error: could not find $name and its checksum" >&2
    exit 1
  fi
  file="$(basename "$url")"
  dest="$CACHE/$file"
  if [ -f "$dest" ] && [ "$(sha256 "$dest")" = "$want" ]; then
    echo "ok       $file (already downloaded)"
  else
    echo "fetching $file"
    curl -fL --progress-bar -o "$dest.part" "$url"
    got="$(sha256 "$dest.part")"
    if [ "$got" != "$want" ]; then
      rm -f "$dest.part"
      echo "error: checksum mismatch for $file (expected $want, got $got)" >&2
      exit 1
    fi
    mv "$dest.part" "$dest"
    echo "ok       $file (sha256 verified)"
  fi
  # The FreeDOS CD comes zipped: unpack its ISO next to it.
  if [ "$name" = freedos ]; then
    iso="$(unzip -Z1 "$dest" | grep -i '\.iso$' | head -n 1)"
    [ -f "$CACHE/$iso" ] || unzip -o -q "$dest" "$iso" -d "$CACHE"
    file="$iso"
  fi
  ln -sf "$file" "$CACHE/$name.iso"
done
echo "Compatibility images are in $CACHE"
