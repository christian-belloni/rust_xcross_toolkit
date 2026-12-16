#!/usr/bin/env python3
"""Prints true if the uniffi-bindgen binary must be rebuilt between revisions."""

import subprocess
import sys

# Inputs of the uniffi-bindgen binary.
PATHS = [
    "MODULE.bazel",
    "rust_xcross_toolkit/private/binary_repository.bzl",
    "tools/uniffi_bindgen/Cargo.lock",
    "tools/uniffi_bindgen/Cargo.toml",
    "tools/uniffi_bindgen/src",
]


def _git(args, directory):
    return subprocess.run(
        ["git", *args],
        cwd=directory,
        capture_output=True,
    )


def changed(previous, tag, directory=None):
    """Returns whether the binary inputs changed between two revisions."""
    if not previous or _git(["rev-parse", "-q", "--verify", previous], directory).returncode != 0:
        return True
    # `git diff --quiet` exits 0 when nothing changed and 1 otherwise.
    return _git(["diff", "--quiet", previous, tag, "--", *PATHS], directory).returncode != 0


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: binaries_changed.py <previous-tag> <tag>")
    print("true" if changed(sys.argv[1], sys.argv[2]) else "false")


if __name__ == "__main__":
    main()
