#!/usr/bin/env python3
"""Extracts a .app archive and assembles macOS installer packages (.pkg).

Signing is not done here: `macos_pkg` only unpacks the application payload and
runs pkgbuild/productbuild. The packaging toolchain's codesign wrapper signs
the payload and the product archive.
"""

import argparse
import contextlib
import os
import shutil
import plistlib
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
    """Returns the top-level .app bundle name in a zip listing."""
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


def extract(archive, destination):
    """Extracts the archive into destination and returns the .app name.

    Preserves Unix modes and symlinks, which `zipfile.extractall` drops.
    """
    if os.path.isdir(archive):
        # rules_apple can provide the bundle as a tree artifact.
        app = os.path.basename(archive.rstrip("/"))
        copy(archive, os.path.join(destination, app))
        return app
    with zipfile.ZipFile(archive) as bundle:
        app = find_app(bundle.namelist())
        for info in bundle.infolist():
            mode = info.external_attr >> 16
            path = os.path.join(destination, info.filename)
            if stat.S_ISLNK(mode):
                os.makedirs(os.path.dirname(path), exist_ok=True)
                if os.path.lexists(path):
                    os.remove(path)
                os.symlink(bundle.read(info).decode(), path)
                continue
            extracted = bundle.extract(info, destination)
            if mode:
                os.chmod(extracted, mode & 0o777)
    return app


def payload_app(payload):
    """Returns the .app bundle name inside an extracted payload directory."""
    apps = sorted(
        entry for entry in os.listdir(payload) if entry.endswith(".app")
    )
    if not apps:
        raise SystemExit("no .app bundle found in the payload directory")
    return apps[0]


def bundle_metadata(app_path):
    """Returns (identifier, version) from an app's Info.plist."""
    with open(os.path.join(app_path, "Contents", "Info.plist"), "rb") as f:
        plist = plistlib.load(f)
    identifier = plist.get("CFBundleIdentifier", "")
    version = plist.get("CFBundleShortVersionString") or plist.get("CFBundleVersion") or ""
    return identifier, version


def productbuild_argv(productbuild, component, output):
    """Builds an unsigned product archive from a component package."""
    return [productbuild, "--package", component, output]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--archive", default="")
    parser.add_argument("--payload-dir", required=True)
    parser.add_argument("--output", default="")
    parser.add_argument("--identifier", default="")
    parser.add_argument("--version", default="")
    parser.add_argument("--install-location", default="/Applications")
    parser.add_argument("--work-dir", default="")
    args = parser.parse_args()

    if args.archive:
        os.makedirs(args.payload_dir, exist_ok=True)
        print("Extracted %s" % extract(args.archive, args.payload_dir))
        return

    if not args.output:
        parser.error("--output is required when assembling a package")

    app = payload_app(args.payload_dir)
    identifier = args.identifier
    version = args.version
    if not identifier or not version:
        found_identifier, found_version = bundle_metadata(os.path.join(args.payload_dir, app))
        identifier = identifier or found_identifier
        version = version or found_version
    if not identifier:
        raise SystemExit("cannot determine the bundle identifier; pass --identifier")
    if not version:
        raise SystemExit("cannot determine the version; pass --version")

    with work_directory(args.work_dir) as work:
        # Sandboxed payload files are symlinks; pkgbuild would archive the
        # links instead of the application.
        staged = os.path.join(work, "payload")
        copy(args.payload_dir, staged)
        component = os.path.join(work, "component.pkg")
        subprocess.run(
            [
                find_tool("pkgbuild"),
                "--root", staged,
                "--identifier", identifier,
                "--version", version,
                "--install-location", args.install_location,
                component,
            ],
            check=True,
        )
        subprocess.run(
            productbuild_argv(find_tool("productbuild"), component, args.output),
            check=True,
        )

    print("Packaged %s" % app)


if __name__ == "__main__":
    main()
