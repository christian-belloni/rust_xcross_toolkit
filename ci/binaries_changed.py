#!/usr/bin/env python3
"""Prints true if the uniffi-bindgen binary must be rebuilt between revisions."""

import subprocess
import sys

# Inputs of the uniffi-bindgen binary (MODULE.bazel is handled separately).
PATHS = [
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


def _module_inputs(directory, revision):
    """Returns MODULE.bazel without the module version (a release bump)."""
    result = _git(["show", f"{revision}:MODULE.bazel"], directory)
    if result.returncode != 0:
        return None

    kept = []
    in_module = False
    for line in result.stdout.decode().splitlines():
        if line.startswith("module("):
            in_module = True
        elif in_module and line.startswith(")"):
            in_module = False
        elif in_module and line.strip().startswith("version ="):
            continue
        kept.append(line)
    return "\n".join(kept)


def changed(previous, tag, directory=None):
    """Returns whether the binary inputs changed between two revisions."""
    if not previous or _git(["rev-parse", "-q", "--verify", previous], directory).returncode != 0:
        return True

    # `git diff --quiet` exits 0 when nothing changed and 1 otherwise.
    if _git(["diff", "--quiet", previous, tag, "--", *PATHS], directory).returncode != 0:
        return True

    # Ignore the module version bump, but not other MODULE.bazel changes.
    return _module_inputs(directory, previous) != _module_inputs(directory, tag)


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: binaries_changed.py <previous-tag> <tag>")
    print("true" if changed(sys.argv[1], sys.argv[2]) else "false")


if __name__ == "__main__":
    main()
