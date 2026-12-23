#!/usr/bin/env bash
# End-to-end boot tests: fetches the Alpine test ISOs if needed, then boots them headless
# (aarch64 natively where possible, x86_64 under TCG) and waits for "login:" on serial, then
# checks shared folders in both guests.
# Takes a few minutes. Needs QEMU, qemu-img and the edk2 firmware.
set -euo pipefail
cd "$(dirname "$0")/.."

scripts/fetch-test-images.sh
cargo test -p jellybean-core --test boot_alpine --locked -- --ignored --nocapture --test-threads=1
# Shared folders (virtio-9p): mount, read, write and the read-only refusal in both guests.
cargo test -p jellybean-core --test shared_folders --locked -- --ignored --nocapture --test-threads=1
