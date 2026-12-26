#!/usr/bin/env bash
set -euo pipefail

PKGUTIL=$(/usr/bin/xcrun --find pkgutil 2>/dev/null || echo /usr/sbin/pkgutil)

# rules_apple embedded the macOS provisioning profile in the app bundle.
"$PKGUTIL" --payload-files "$PKG" | grep -q 'Contents/embedded.provisionprofile'

echo "macOS profile package OK"
