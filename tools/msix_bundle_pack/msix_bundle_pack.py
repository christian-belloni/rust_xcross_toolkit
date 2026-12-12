#!/usr/bin/env python3
"""Assembles an unsigned MSIX bundle (.msixbundle).

A bundle is an OPC zip containing the child .msix files (stored, never
compressed), a bundle manifest under AppxMetadata/, and a block map that covers
the bundle manifest only. Package `Offset` values address the child payload data
(local header offset + local file header size).

Usage: msix_bundle_pack --out app.msixbundle --identity Name --publisher CN=...
    --version 1.0.0.0 --package path/to/app.msix|arch|version [...]
"""

import argparse
import base64
import hashlib
import xml.sax.saxutils
import zipfile

_FIXED_DATE = (1980, 1, 1, 0, 0, 0)
_BLOCK_SIZE = 65536
_MANIFEST_NAME = "AppxMetadata/AppxBundleManifest.xml"


def _escape(value):
    return xml.sax.saxutils.escape(value, {'"': "&quot;"})


def _lfh_size(name):
    return 30 + len(name.encode("utf-8"))


def _write_stored(zf, name, data):
    """Writes an uncompressed entry and returns (data offset, size)."""
    info = zipfile.ZipInfo(name, date_time=_FIXED_DATE)
    info.compress_type = zipfile.ZIP_STORED
    info.external_attr = (0o100000 | 0o644) << 16
    zf.writestr(info, data)
    return (info.header_offset + _lfh_size(name), len(data))


def _block_map(name, data):
    lines = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<BlockMap xmlns="http://schemas.microsoft.com/appx/2010/blockmap"'
        ' HashMethod="http://www.w3.org/2001/04/xmlenc#sha256">',
        '  <File Name="{}" Size="{}" LfhSize="{}">'.format(_escape(name), len(data), _lfh_size(name)),
    ]
    for offset in range(0, len(data), _BLOCK_SIZE):
        digest = hashlib.sha256(data[offset : offset + _BLOCK_SIZE]).digest()
        lines.append('    <Block Hash="{}" />'.format(base64.b64encode(digest).decode("ascii")))
    lines.append("  </File>")
    lines.append("</BlockMap>")
    return ("\n".join(lines) + "\n").encode("utf-8")


def _content_types():
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">\n'
        '  <Default Extension="msix" ContentType="application/vnd.ms-appx" />\n'
        '  <Default Extension="xml" ContentType="application/vnd.ms-appx.bundlemanifest+xml" />\n'
        '  <Override PartName="/AppxBlockMap.xml" ContentType="application/vnd.ms-appx.blockmap+xml" />\n'
        "</Types>\n"
    )


def _manifest(identity, publisher, version, packages):
    lines = [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<Bundle xmlns="http://schemas.microsoft.com/appx/2013/bundle" SchemaVersion="3.0">',
        '  <Identity Name="{}" Publisher="{}" Version="{}" />'.format(
            _escape(identity), _escape(publisher), version
        ),
        "  <Packages>",
    ]
    for package in packages:
        lines.append(
            '    <Package Type="application" Version="{}" Architecture="{}"'
            ' FileName="{}" Offset="{}" Size="{}" />'.format(
                package["version"],
                package["architecture"],
                _escape(package["name"]),
                package["offset"],
                package["size"],
            )
        )
    lines.extend(["  </Packages>", "</Bundle>"])
    return ("\n".join(lines) + "\n").encode("utf-8")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", required=True)
    parser.add_argument("--identity", required=True)
    parser.add_argument("--publisher", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--package", action="append", default=[], help="SRC|ARCH|VERSION")
    args = parser.parse_args()

    packages = []
    with zipfile.ZipFile(args.out, "w") as zf:
        _write_stored(zf, "[Content_Types].xml", _content_types().encode("utf-8"))

        for spec in args.package:
            src, architecture, version = spec.split("|")
            with open(src, "rb") as f:
                data = f.read()
            name = src.replace("\\", "/").rsplit("/", 1)[-1]
            offset, size = _write_stored(zf, name, data)
            packages.append({
                "architecture": architecture,
                "name": name,
                "offset": offset,
                "size": size,
                "version": version,
            })

        manifest = _manifest(args.identity, args.publisher, args.version, packages)
        _write_stored(zf, "AppxBlockMap.xml", _block_map(_MANIFEST_NAME, manifest))
        _write_stored(zf, _MANIFEST_NAME, manifest)


if __name__ == "__main__":
    main()
