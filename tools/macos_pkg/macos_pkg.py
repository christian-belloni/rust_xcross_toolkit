#!/usr/bin/env python3
"""Builds a macOS installer package (.pkg) from an archive containing a .app."""

import argparse
import os
import subprocess
import tempfile
import zipfile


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
    """Extracts the archive into destination and returns the .app name."""
    with zipfile.ZipFile(archive) as bundle:
        app = find_app(bundle.namelist())
        bundle.extractall(destination)
    return app


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--archive", required=True)
    parser.add_argument("--output", required=True)
    parser.add_argument("--identifier", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--install-location", default="/Applications")
    args = parser.parse_args()

    with tempfile.TemporaryDirectory() as work:
        payload = os.path.join(work, "payload")
        os.makedirs(payload)
        app = extract(args.archive, payload)

        component = os.path.join(work, "component.pkg")
        subprocess.run(
            [
                find_tool("pkgbuild"),
                "--root", payload,
                "--identifier", args.identifier,
                "--version", args.version,
                "--install-location", args.install_location,
                component,
            ],
            check=True,
        )
        subprocess.run(
            [find_tool("productbuild"), "--package", component, args.output],
            check=True,
        )

        print("Packaged %s" % app)


if __name__ == "__main__":
    main()
