#!/usr/bin/env bash
set -euo pipefail

# The pkg payload contains the application bundle...
/usr/sbin/pkgutil --payload-files "$PKG" | grep -q '\.app/'

# ...and the dmg is a readable disk image.
/usr/bin/hdiutil imageinfo "$DMG" >/dev/null

echo "macOS package OK"
