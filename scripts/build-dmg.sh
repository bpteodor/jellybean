#!/usr/bin/env bash
# Builds the release app and DMG (macOS). Output: target/release/bundle/{macos,dmg}/.
# Signs ad hoc unless APPLE_SIGNING_IDENTITY names a Developer ID (see scripts/sign-notarize.sh).
set -euo pipefail
cd "$(dirname "$0")/.."
[ -d node_modules ] || npm ci
npm run tauri build -- --bundles app,dmg "$@"
dir="${CARGO_TARGET_DIR:-target}/release/bundle"
app="$dir/macos/Jellybean.app"
codesign --verify --deep --strict "$app"
echo "App: $app"
ls "$dir"/dmg/*.dmg
