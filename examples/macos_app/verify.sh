#!/usr/bin/env bash
set -euo pipefail

# Resolve tools through xcrun (honors DEVELOPER_DIR / xcode-select).
PKGUTIL=$(/usr/bin/xcrun --find pkgutil)
HDIUTIL=$(/usr/bin/xcrun --find hdiutil)

# The pkg payload contains the application bundle...
"$PKGUTIL" --payload-files "$PKG" | grep -q '\.app/'

# ...and the dmg is a readable disk image.
"$HDIUTIL" imageinfo "$DMG" >/dev/null

echo "macOS package OK"
