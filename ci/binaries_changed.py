#!/usr/bin/env python3
"""Prints whether a Rust tool's prebuilt binary must be rebuilt between revisions."""

import os
import subprocess
import sys
import tempfile

# Per binary: the crate hub declared in MODULE.bazel, the inputs that change
# the binary, and the files that only wire it into a toolchain (compared
# without load statements).
BINARIES = {
    "dmg-pack": {
        "crate_hub": "dmg_pack_crates",
        "paths": [
            "tools/dmg_pack/Cargo.lock",
            "tools/dmg_pack/Cargo.toml",
            "tools/dmg_pack/src",
        ],
        "load_insensitive": {
            "toolchains/prebuilt_binaries.bzl": None,
        },
    },
    "notary": {
        "crate_hub": "notary_crates",
        "paths": [
            "tools/notary/Cargo.lock",
            "tools/notary/Cargo.toml",
            "tools/notary/src",
        ],
        "load_insensitive": {
            "toolchains/prebuilt_binaries.bzl": None,
        },
    },
    "pkg-pack": {
        "crate_hub": "pkg_pack_crates",
        "paths": [
            "tools/pkg_pack/Cargo.lock",
            "tools/pkg_pack/Cargo.toml",
            "tools/pkg_pack/src",
        ],
        "load_insensitive": {
            "toolchains/prebuilt_binaries.bzl": None,
        },
    },
    "secretctl": {
        "crate_hub": "secretctl_crates",
        "paths": [
            "tools/apple_profile",
            "tools/secretctl/Cargo.lock",
            "tools/secretctl/Cargo.toml",
            "tools/secretctl/src",
        ],
        "load_insensitive": {
            "toolchains/prebuilt_binaries.bzl": None,
        },
    },
    "store-upload": {
        "crate_hub": "store_upload_crates",
        "paths": [
            "tools/store_upload/Cargo.lock",
            "tools/store_upload/Cargo.toml",
            "tools/store_upload/src",
        ],
        "load_insensitive": {},
    },
    "uniffi-bindgen": {
        "crate_hub": "rust_xcross_toolkit_uniffi_bindgen_crates",
        "paths": [
            "tools/uniffi_bindgen/Cargo.lock",
            "tools/uniffi_bindgen/Cargo.toml",
            "tools/uniffi_bindgen/src",
        ],
        "load_insensitive": {
            "rust_xcross_toolkit/uniffi/private/binary_repository.bzl": "rust_xcross_toolkit/private/binary_repository.bzl",
        },
    },
}


def _git(args, directory):
    return subprocess.run(
        ["git", *args],
        cwd=directory,
        capture_output=True,
    )


def _module_inputs(directory, revision, crate_hub):
    """Returns the MODULE.bazel parts that affect one binary.

    Only the Rust toolchain declaration and the binary's crate hub are kept,
    so unrelated module changes (and the release version bump) don't trigger
    a rebuild.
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
            if "rust_toolchains.toolchain(" in text or crate_hub in text:
                blocks.append(text)
            current = None
    return "\n".join(blocks)


def _without_loads(directory, revision, path, legacy=None):
    for candidate in [path, legacy]:
        if not candidate:
            continue
        result = _git(["show", f"{revision}:{candidate}"], directory)
        if result.returncode == 0:
            return "\n".join(
                line for line in result.stdout.decode().splitlines() if not line.startswith("load(")
            )
    return None


def changed(binary, previous, tag, directory=None):
    """Returns whether the binary's inputs changed between two revisions."""
    if binary not in BINARIES:
        raise ValueError(f"unknown binary: {binary}")
    spec = BINARIES[binary]

    if not previous or _git(["rev-parse", "-q", "--verify", previous], directory).returncode != 0:
        return True

    # `git diff --quiet` exits 0 when nothing changed and 1 otherwise.
    load_insensitive = spec["load_insensitive"]
    paths = [path for path in spec["paths"] if path not in load_insensitive]
    if _git(["diff", "--quiet", previous, tag, "--", *paths], directory).returncode != 0:
        return True
    for path, legacy in load_insensitive.items():
        if _without_loads(directory, previous, path, legacy) != _without_loads(
            directory, tag, path, legacy
        ):
            return True

    # Ignore the module version bump, but not other MODULE.bazel changes.
    return _module_inputs(directory, previous, spec["crate_hub"]) != _module_inputs(
        directory, tag, spec["crate_hub"]
    )


# Inputs that affect the published container image.
IMAGE_PATHS = [
    ".bazelrc",
    ".bazelversion",
    "MODULE.bazel",
    "MODULE.bazel.lock",
    "rust_xcross_toolkit",
    "toolchains",
    "tools/secret_store/BUILD",
    "tools/secret_store/Cargo.lock",
    "tools/secret_store/Cargo.toml",
    "tools/secret_store/Dockerfile",
    "tools/secret_store/container-config.json",
    "tools/secret_store/src",
]


def image_changed(previous, tag, directory=None):
    """Returns whether the container image inputs changed between revisions."""
    if not previous or _git(["rev-parse", "-q", "--verify", previous], directory).returncode != 0:
        return True
    return _git(
        ["diff", "--quiet", previous, tag, "--", *IMAGE_PATHS], directory
    ).returncode != 0


def _run(arguments):
    return subprocess.run(arguments, capture_output=True, text=True)


def attested(repository, tag, asset, triple, run=None):
    """Returns whether a previous archive of the tool has an attestation.

    Args:
        repository: owner/name on GitHub.
        tag: previous release tag.
        asset: release asset prefix, e.g. "pkg_pack".
        triple: one platform triple; attestations are created for every
            archive of a tool, so one representative file is enough.
        run: command runner (tests inject a fake).
    """
    run = run or _run
    version = tag.removeprefix("v")
    name = "%s-%s-%s.tar.gz" % (asset, version, triple)
    with tempfile.TemporaryDirectory() as work:
        download = run([
            "gh", "release", "download", tag,
            "--repo", repository,
            "--pattern", name,
            "--dir", work,
        ])
        if download.returncode != 0:
            return False
        path = os.path.join(work, name)
        if not os.path.exists(path):
            return False
        return run([
            "gh", "attestation", "verify", path, "--repo", repository,
        ]).returncode == 0


def main():
    if sys.argv[1:2] == ["--image"]:
        if len(sys.argv) != 4:
            sys.exit("usage: binaries_changed.py --image <previous-tag> <tag>")
        print("true" if image_changed(sys.argv[2], sys.argv[3]) else "false")
        return
    if sys.argv[1:2] == ["--attested"]:
        if len(sys.argv) != 6:
            sys.exit(
                "usage: binaries_changed.py --attested <repository> <tag> <asset> <triple>"
            )
        _, repository, tag, asset, triple = sys.argv[1:]
        print("true" if attested(repository, tag, asset, triple) else "false")
        return
    if len(sys.argv) != 4:
        sys.exit("usage: binaries_changed.py <binary> <previous-tag> <tag>")
    binary, previous, tag = sys.argv[1:]
    if binary not in BINARIES:
        sys.exit("unknown binary: {} (expected one of {})".format(
            binary, ", ".join(sorted(BINARIES))
        ))
    print("true" if changed(binary, previous, tag) else "false")


if __name__ == "__main__":
    main()
