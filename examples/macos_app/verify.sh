#!/usr/bin/env bash
set -euo pipefail

# Prefer xcrun (honors DEVELOPER_DIR / xcode-select), but pkgutil and hdiutil
# are OS tools that some Xcode toolchains don't expose through xcrun.
PKGUTIL=$(/usr/bin/xcrun --find pkgutil 2>/dev/null || echo /usr/sbin/pkgutil)
HDIUTIL=$(/usr/bin/xcrun --find hdiutil 2>/dev/null || echo /usr/bin/hdiutil)

# The pkg payload contains the application bundle...
"$PKGUTIL" --payload-files "$PKG" | grep -q '\.app/'

# ...and so does the package whose payload was re-signed by the codesign
# wrapper (the signature is verified by the build itself).
"$PKGUTIL" --payload-files "$PKG_SIGNED" | grep -q '\.app/'

# ...and the dmg is a readable disk image (also after signing it).
"$HDIUTIL" imageinfo "$DMG" >/dev/null
"$HDIUTIL" imageinfo "$DMG_SIGNED" >/dev/null
"$HDIUTIL" imageinfo "$DMG_PAYLOAD_SIGNED" >/dev/null

# Stapling works in a declared directory, never in TMPDIR; it is left empty.
test -d "$PKG_STAGING"
test -z "$(ls -A "$PKG_STAGING")"

# Dry-run notarization copies the artifacts unchanged.
cmp "$PKG" "$PKG_NOTARIZED"
cmp "$DMG" "$DMG_NOTARIZED"

echo "macOS package OK"
