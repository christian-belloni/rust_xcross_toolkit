#!/usr/bin/env python3
"""Prints true if the uniffi-bindgen binary must be rebuilt between revisions."""

import subprocess
import sys

# Inputs of the uniffi-bindgen binary (MODULE.bazel is handled separately).
PATHS = [
    "rust_xcross_toolkit/uniffi/private/binary_repository.bzl",
    "tools/uniffi_bindgen/Cargo.lock",
    "tools/uniffi_bindgen/Cargo.toml",
    "tools/uniffi_bindgen/src",
]

# binary_repository.bzl only wires the binary into a toolchain; load target
# renames don't change the binary, so it is compared without load statements.
LOAD_INSENSITIVE = ["rust_xcross_toolkit/uniffi/private/binary_repository.bzl"]

# Where the files moved from; older revisions are looked up at the old path.
LEGACY_PATHS = {
    "rust_xcross_toolkit/uniffi/private/binary_repository.bzl": "rust_xcross_toolkit/private/binary_repository.bzl",
}


def _git(args, directory):
    return subprocess.run(
        ["git", *args],
        cwd=directory,
        capture_output=True,
    )


def _module_inputs(directory, revision):
    """Returns the MODULE.bazel parts that affect the uniffi-bindgen binary.

    Only the Rust toolchain declaration and the bindgen crate hub are kept, so
    unrelated module changes (and the release version bump) don't trigger a
    rebuild.
    """
    result = _git(["show", f"{revision}:MODULE.bazel"], directory)
    if result.returncode != 0:
        return None

    blocks = []
    current = None
    depth = 0
    for line in result.stdout.decode().splitlines():
        stripped = line.strip()
        if current is None:
            if not stripped.startswith(("rust_toolchains.toolchain(", "crate.from_cargo(")):
                continue
            current = []
            depth = 0
        current.append(line)
        depth += stripped.count("(") - stripped.count(")")
        if depth <= 0:
            text = "\n".join(current)
            if (
                "rust_toolchains.toolchain(" in text
                or "rust_xcross_toolkit_uniffi_bindgen_crates" in text
            ):
                blocks.append(text)
            current = None
    return "\n".join(blocks)


def _without_loads(directory, revision, path):
    for candidate in [path, LEGACY_PATHS.get(path)]:
        if not candidate:
            continue
        result = _git(["show", f"{revision}:{candidate}"], directory)
        if result.returncode == 0:
            return "\n".join(
                line for line in result.stdout.decode().splitlines() if not line.startswith("load(")
            )
    return None


def changed(previous, tag, directory=None):
    """Returns whether the binary inputs changed between two revisions."""
    if not previous or _git(["rev-parse", "-q", "--verify", previous], directory).returncode != 0:
        return True

    # `git diff --quiet` exits 0 when nothing changed and 1 otherwise.
    paths = [path for path in PATHS if path not in LOAD_INSENSITIVE]
    if _git(["diff", "--quiet", previous, tag, "--", *paths], directory).returncode != 0:
        return True
    for path in LOAD_INSENSITIVE:
        if _without_loads(directory, previous, path) != _without_loads(directory, tag, path):
            return True

    # Ignore the module version bump, but not other MODULE.bazel changes.
    return _module_inputs(directory, previous) != _module_inputs(directory, tag)


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: binaries_changed.py <previous-tag> <tag>")
    print("true" if changed(sys.argv[1], sys.argv[2]) else "false")


if __name__ == "__main__":
    main()
