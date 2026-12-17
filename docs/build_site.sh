#!/usr/bin/env bash
# Assembles the MkDocs source tree from docs/ and builds the documentation site.
# Extra arguments are forwarded to `mkdocs build` (for example --strict).
set -euo pipefail

cd "$(dirname "$0")/.."

rm -rf site_src
mkdir -p site_src

cp docs/*.md site_src/
cp README.md site_src/index.md
cp rust_xcross_toolkit/deploy/windows/README.md site_src/windows-packaging.md

# Rewrite links that point outside docs/.
python3 - <<'PY'
import pathlib

replacements = {
    "docs/credentials.md": "credentials.md",
    "docs/toolchains.md": "toolchains.md",
    "docs/android_packaging_guide.md": "android_packaging_guide.md",
    "docs/apple_packaging_guide.md": "apple_packaging_guide.md",
    "rust_xcross_toolkit/deploy/windows/README.md": "windows-packaging.md",
    "AGENTS.md": "https://github.com/christian-belloni/rust_xcross_toolkit/blob/master/AGENTS.md",
    "LICENSE": "https://github.com/christian-belloni/rust_xcross_toolkit/blob/master/LICENSE",
}

index = pathlib.Path("site_src/index.md")
text = index.read_text()
for old, new in replacements.items():
    text = text.replace("](%s)" % old, "](%s)" % new)
index.write_text(text)
PY

mkdocs build "$@"
