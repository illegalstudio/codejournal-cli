#!/usr/bin/env bash
# Signs a macOS release binary with the Developer ID certificate and notarizes it with Apple.
# A bare executable cannot carry a stapled ticket: Gatekeeper fetches it online on first run.
set -euo pipefail
binary="${1:?Binary path required}"
: "${APPLE_CERTIFICATE_P12:?Set the base64 Developer ID certificate}"
: "${APPLE_CERTIFICATE_PASSWORD:?Set the signing certificate password}"
: "${APPLE_SIGNING_IDENTITY:?Set the Developer ID signing identity}"
: "${APPLE_ID:?Set the Apple ID used for notarization}"
: "${APPLE_TEAM_ID:?Set the Apple team ID}"
: "${APPLE_APP_PASSWORD:?Set the app-specific password used for notarization}"
work="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/cj-sign.XXXXXX")"
keychain="$work/signing.keychain-db"
previous_keychains="$(security list-keychains -d user | tr -d '"')"
cleanup() {
  # shellcheck disable=SC2086
  security list-keychains -d user -s $previous_keychains >/dev/null 2>&1 || true
  security delete-keychain "$keychain" >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT
password="$(openssl rand -hex 32)"
python3 - "$work/certificate.p12" <<'PYTHON'
import base64
import os
import pathlib
import sys
encoded = ''.join(os.environ['APPLE_CERTIFICATE_P12'].split())
pathlib.Path(sys.argv[1]).write_bytes(base64.b64decode(encoded, validate=True))
PYTHON
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 3600 "$keychain"
security unlock-keychain -p "$password" "$keychain"
security import "$work/certificate.p12" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" -f pkcs12 -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
# shellcheck disable=SC2086
security list-keychains -d user -s "$keychain" $previous_keychains
codesign --keychain "$keychain" --sign "$APPLE_SIGNING_IDENTITY" --options runtime --timestamp --force "$binary"
codesign --verify --strict --verbose=2 "$binary"
codesign --display --verbose=2 "$binary" 2>&1 | grep -E '^(Authority|TeamIdentifier|Runtime Version)='

archive="$work/$(basename "$binary").zip"
ditto -c -k --keepParent "$binary" "$archive"
xcrun notarytool submit "$archive" --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" \
  --password "$APPLE_APP_PASSWORD" --wait --timeout 45m --output-format json > "$work/notary.json" || true
field() {
  python3 -c 'import json, sys
try: print(json.load(open(sys.argv[1])).get(sys.argv[2], ""))
except ValueError: print("")' "$work/notary.json" "$1"
}
status="$(field status)"
submission="$(field id)"
printf 'Notarization %s: %s\n' "$submission" "$status"
if [[ "$status" != Accepted ]]; then
  if [[ -n "$submission" ]]; then
    xcrun notarytool log "$submission" --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" \
      --password "$APPLE_APP_PASSWORD" || true
  fi
  exit 1
fi
