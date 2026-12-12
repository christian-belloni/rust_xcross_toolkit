#!/usr/bin/env python3
"""Assembles an unsigned MSIX archive.

MSIX is an Open Packaging Conventions (OPC) zip. This tool writes the
`[Content_Types].xml` part first, then `AppxBlockMap.xml`, `AppxManifest.xml`
and the payload. The signature part is added when the package is signed.

Usage: msix_pack --out app.msix --manifest AppxManifest.xml \\
    --content-types '[Content_Types].xml' --file path/to/file=path/in/package
"""

import argparse
import base64
import hashlib
import os
import xml.sax.saxutils
import zipfile

_FIXED_DATE = (1980, 1, 1, 0, 0, 0)
_BLOCK_SIZE = 65536


def _escape(value):
    return xml.sax.saxutils.escape(value, {'"': "&quot;"})


def _read(path):
    with open(path, "rb") as f:
        return f.read()


def _block_hashes(data):
    return [
        hashlib.sha256(data[offset : offset + _BLOCK_SIZE]).digest()
        for offset in range(0, len(data), _BLOCK_SIZE)
    ]


def _block_map(parts):
    """Renders AppxBlockMap.xml.

    `parts` is a list of (name, data) tuples, excluding the block map itself.
    `LfhSize` is the local file header size: 30 bytes plus the file name (no
    extra field is written for these entries).
    """
    lines = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<BlockMap xmlns="http://schemas.microsoft.com/appx/2010/blockmap"'
        ' HashMethod="http://www.w3.org/2001/04/xmlenc#sha256">',
    ]
    for name, data in sorted(parts):
        lines.append(
            '  <File Name="{}" Size="{}" LfhSize="{}">'.format(
                _escape(name),
                len(data),
                30 + len(name.encode("utf-8")),
            )
        )
        for digest in _block_hashes(data):
            lines.append('    <Block Hash="{}" />'.format(base64.b64encode(digest).decode("ascii")))
        lines.append("  </File>")
    lines.append("</BlockMap>")
    return ("\n".join(lines) + "\n").encode("utf-8")


def _write_entry(zf, name, data, mode=0o644):
    info = zipfile.ZipInfo(name, date_time=_FIXED_DATE)
    info.compress_type = zipfile.ZIP_DEFLATED
    info.external_attr = (0o100000 | mode) << 16
    zf.writestr(info, data)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--manifest", required=True)
    parser.add_argument("--content-types", required=True)
    parser.add_argument("--file", action="append", default=[], help="SRC=DEST")
    args = parser.parse_args()

    parts = [
        ("[Content_Types].xml", _read(args.content_types), 0o644),
        ("AppxManifest.xml", _read(args.manifest), 0o644),
    ]
    for entry in args.file:
        src, dest = entry.split("=", 1)
        mode = 0o755 if os.access(src, os.X_OK) else 0o644
        parts.append((dest, _read(src), mode))

    block_map = _block_map([(name, data) for (name, data, _) in parts])

    with zipfile.ZipFile(args.out, "w") as zf:
        _write_entry(zf, "[Content_Types].xml", parts[0][1], parts[0][2])
        _write_entry(zf, "AppxBlockMap.xml", block_map)
        for name, data, mode in parts[1:]:
            _write_entry(zf, name, data, mode)


if __name__ == "__main__":
    main()
