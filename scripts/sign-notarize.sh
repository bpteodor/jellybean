#!/usr/bin/env bash
# Builds a Developer ID-signed, notarised and stapled DMG. Needs an Apple Developer account.
#
# One-time setup:
#   1. Install your "Developer ID Application" certificate in the login keychain; check with
#        security find-identity -v -p codesigning
#   2. Store notarisation credentials in the keychain (app-specific password from appleid.apple.com):
#        xcrun notarytool store-credentials jellybean-notary --apple-id <you@example.com> --team-id <TEAMID>
#
# Then:
#   APPLE_SIGNING_IDENTITY="Developer ID Application: <Name> (<TEAMID>)" \
#   NOTARY_PROFILE=jellybean-notary scripts/sign-notarize.sh
set -euo pipefail
cd "$(dirname "$0")/.."

: "${APPLE_SIGNING_IDENTITY:?set APPLE_SIGNING_IDENTITY to your Developer ID Application identity (see the header of this script)}"
: "${NOTARY_PROFILE:?set NOTARY_PROFILE to a notarytool keychain profile (see the header of this script)}"

if ! security find-identity -v -p codesigning | grep -qF "$APPLE_SIGNING_IDENTITY"; then
  echo "error: no valid signing identity \"$APPLE_SIGNING_IDENTITY\" in the keychain" >&2
  exit 1
fi

# Tauri signs the app (hardened runtime, secure timestamp) with the identity given here.
config=$(printf '{"bundle":{"macOS":{"signingIdentity":"%s"}}}' "$APPLE_SIGNING_IDENTITY")
scripts/build-dmg.sh --config "$config"

dir="${CARGO_TARGET_DIR:-target}/release/bundle"
app="$dir/macos/Jellybean.app"
dmg=$(ls -t "$dir"/dmg/*.dmg | head -1)

codesign --force --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$dmg"
xcrun notarytool submit "$dmg" --keychain-profile "$NOTARY_PROFILE" --wait
xcrun stapler staple "$dmg"

# Gatekeeper's view, as on a user's Mac.
spctl --assess --type open --context context:primary-signature -vv "$dmg"
codesign --verify --deep --strict -vv "$app"
echo "Signed and notarised: $dmg"
