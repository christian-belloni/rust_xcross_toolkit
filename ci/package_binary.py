#!/usr/bin/env python3
"""Packages one built binary as a release asset.

usage: package_binary.py <tool> <triple> <tag> <dist dir>
"""

import os
import shutil
import sys
import tarfile
import tempfile

from binaries import TOOLS


def main():
    tool, triple, tag, dist = sys.argv[1:5]
    version = tag.removeprefix("v")
    info = TOOLS[tool]

    source = info["path"]
    windows = triple.endswith("windows-gnullvm")
    if not os.path.exists(source):
        source += ".exe"
    if not os.path.exists(source):
        sys.exit("missing binary %s" % source)

    member = info["asset"] + (".exe" if windows else "")
    os.makedirs(dist, exist_ok=True)
    archive = os.path.join(dist, "%s-%s-%s.tar.gz" % (info["asset"], version, triple))

    with tempfile.TemporaryDirectory() as work:
        shutil.copy2(source, os.path.join(work, member))
        shutil.copy2("LICENSE", os.path.join(work, "LICENSE"))
        with tarfile.open(archive, "w:gz") as tar:
            for name in [member, "LICENSE"]:
                tar.add(os.path.join(work, name), arcname=name)
    print(archive)


if __name__ == "__main__":
    main()
