"""Copies payload trees out of Bazel's sandbox.

Sandboxes materialize input files as absolute symlinks. Tools that archive a
tree (pkgbuild, hdiutil, rcodesign, embala) must see real files: codesign
refuses to sign a bundle made of symlinks, and pkgbuild would archive the
links themselves instead of the application.
"""

import os
import shutil
import stat


def _make_writable(path):
    """Adds owner write permission (Bazel outputs are read-only)."""
    os.chmod(path, os.stat(path).st_mode | stat.S_IWUSR)


def copy(source, destination):
    """Copies a file or directory, materializing absolute symlinks.

    Relative symlinks are preserved: they are part of a bundle's layout (for
    example framework versions). Absolute links only appear when a sandbox
    materializes inputs, so their content is copied instead.

    Copies are made writable: signing and packaging tools rewrite them.
    """
    if os.path.islink(source):
        target = os.readlink(source)
        if os.path.isabs(target):
            resolved = os.path.realpath(source)
            if os.path.isdir(resolved):
                shutil.copytree(resolved, destination, symlinks=True, dirs_exist_ok=True)
                _make_writable(destination)
            else:
                shutil.copy2(resolved, destination)
                _make_writable(destination)
            return
        os.symlink(target, destination)
        return
    if os.path.isdir(source):
        os.makedirs(destination, exist_ok=True)
        for name in os.listdir(source):
            copy(os.path.join(source, name), os.path.join(destination, name))
        return
    shutil.copy2(source, destination)
    _make_writable(destination)
