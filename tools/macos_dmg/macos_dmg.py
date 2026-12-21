#!/usr/bin/env python3
"""Builds a macOS disk image (.dmg) from a .app archive or payload."""

import argparse
import contextlib
import os
import shutil
import stat
import subprocess
import tempfile
import zipfile

from tools.payload_tree.payload_tree import copy


@contextlib.contextmanager
def work_directory(path):
    """Yields a scratch directory: the declared one, or a temporary one."""
    if path:
        os.makedirs(path, exist_ok=True)
        try:
            yield path
        finally:
            for name in os.listdir(path):
                entry = os.path.join(path, name)
                if os.path.isdir(entry) and not os.path.islink(entry):
                    shutil.rmtree(entry)
                else:
                    os.remove(entry)
    else:
        with tempfile.TemporaryDirectory() as temporary:
            yield temporary


def find_app(names):
    """Returns the top-level .app bundle name in a listing."""
    apps = sorted(
        {name.split("/")[0] for name in names if name.split("/")[0].endswith(".app")}
    )
    if not apps:
        raise ValueError("no .app bundle found in the archive")
    return apps[0]


def find_tool(name):
    """Resolves an Xcode tool through xcrun, honoring DEVELOPER_DIR."""
    result = subprocess.run(
        ["/usr/bin/xcrun", "--find", name],
        check=True,
        capture_output=True,
        text=True,
    )
    return result.stdout.strip()


def extract(archive, staging):
    """Extracts the archive into staging and returns the .app name."""
    if os.path.isdir(archive):
        # rules_apple can provide the bundle as a tree artifact.
        app = os.path.basename(archive.rstrip("/"))
        copy(archive, os.path.join(staging, app))
        return app
    with zipfile.ZipFile(archive) as bundle:
        app = find_app(bundle.namelist())
        for info in bundle.infolist():
            mode = info.external_attr >> 16
            path = os.path.join(staging, info.filename)
            if stat.S_ISLNK(mode):
                os.makedirs(os.path.dirname(path), exist_ok=True)
                if os.path.lexists(path):
                    os.remove(path)
                os.symlink(bundle.read(info).decode(), path)
                continue
            extracted = bundle.extract(info, staging)
            if mode:
                os.chmod(extracted, mode & 0o777)
    return app


def stage(payload, staging):
    """Copies an extracted payload into staging and returns the .app name."""
    for name in os.listdir(payload):
        copy(os.path.join(payload, name), os.path.join(staging, name))
    return find_app(os.listdir(staging))


def link_applications(staging):
    """Adds the /Applications shortcut users drag the app to."""
    os.symlink("/Applications", os.path.join(staging, "Applications"))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--archive", default="")
    parser.add_argument("--payload-dir", default="")
    parser.add_argument("--output", required=True)
    parser.add_argument("--volume-name", default="Install")
    parser.add_argument("--work-dir", default="")
    args = parser.parse_args()
    if bool(args.archive) == bool(args.payload_dir):
        parser.error("pass exactly one of --archive or --payload-dir")

    with work_directory(args.work_dir) as work:
        staging = os.path.join(work, "staging")
        os.makedirs(staging)
        if args.payload_dir:
            app = stage(args.payload_dir, staging)
        else:
            app = extract(args.archive, staging)
        link_applications(staging)

        subprocess.run(
            [
                find_tool("hdiutil"), "create",
                "-volname", args.volume_name,
                "-srcfolder", staging,
                "-ov",
                "-format", "UDZO",
                args.output,
            ],
            check=True,
        )

        print("Packaged %s" % app)


if __name__ == "__main__":
    main()
