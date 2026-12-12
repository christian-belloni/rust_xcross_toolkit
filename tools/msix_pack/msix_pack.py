#!/usr/bin/env python3
"""Assembles an unsigned MSIX archive.

MSIX is an Open Packaging Conventions (OPC) zip. This tool writes the
`[Content_Types].xml` part first, then `AppxManifest.xml`, then the payload.
The block map and signature parts are added when the package is signed.

Usage: msix_pack --out app.msix --manifest AppxManifest.xml \\
    --content-types '[Content_Types].xml' --file path/to/file=path/in/package
"""

import argparse
import os
import zipfile

_FIXED_DATE = (1980, 1, 1, 0, 0, 0)


def _add(zf, src, dest):
    mode = 0o755 if os.access(src, os.X_OK) else 0o644
    info = zipfile.ZipInfo(dest, date_time=_FIXED_DATE)
    info.compress_type = zipfile.ZIP_DEFLATED
    info.external_attr = (0o100000 | mode) << 16
    with open(src, "rb") as f:
        zf.writestr(info, f.read())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--manifest", required=True)
    parser.add_argument("--content-types", required=True)
    parser.add_argument("--file", action="append", default=[], help="SRC=DEST")
    args = parser.parse_args()

    with zipfile.ZipFile(args.out, "w") as zf:
        _add(zf, args.content_types, "[Content_Types].xml")
        _add(zf, args.manifest, "AppxManifest.xml")
        for entry in args.file:
            src, dest = entry.split("=", 1)
            _add(zf, src, dest)


if __name__ == "__main__":
    main()
