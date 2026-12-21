#!/usr/bin/env python3
"""Binary release metadata and the dynamic GitHub Actions matrix.

One place knows which tools are published, where their Bazel targets and
binaries live, and which platforms they are built for. The release workflow
uses it to build only the changed (tool, platform) pairs in a single matrix.
"""

import argparse
import json

# Tool key -> Bazel target, built binary and release asset prefix.
TOOLS = {
    "uniffi_bindgen": {
        "binary": "uniffi-bindgen",
        "target": "//tools/uniffi_bindgen:uniffi_bindgen",
        "path": "bazel-bin/tools/uniffi_bindgen/uniffi_bindgen",
        "asset": "uniffi-bindgen",
    },
    "store_upload": {
        "binary": "store-upload",
        "target": "//tools/store_upload:store_upload",
        "path": "bazel-bin/tools/store_upload/store_upload",
        "asset": "store_upload",
    },
    "pkg_pack": {
        "binary": "pkg-pack",
        "target": "//tools/pkg_pack:pkg_pack",
        "path": "bazel-bin/tools/pkg_pack/pkg_pack",
        "asset": "pkg_pack",
    },
    "dmg_pack": {
        "binary": "dmg-pack",
        "target": "//tools/dmg_pack:dmg_pack",
        "path": "bazel-bin/tools/dmg_pack/dmg_pack",
        "asset": "dmg_pack",
    },
    "notary": {
        "binary": "notary",
        "target": "//tools/notary:notary",
        "path": "bazel-bin/tools/notary/notary",
        "asset": "notary",
    },
    "secretctl": {
        "binary": "secretctl",
        "target": "//tools/secretctl:secretctl",
        "path": "bazel-bin/tools/secretctl/secretctl",
        "asset": "secretctl",
    },
}

# Target triple, runner and extra Bazel flags.
PLATFORMS = [
    {"triple": "aarch64-apple-darwin", "os": "macos-latest", "platform": ""},
    {
        "triple": "x86_64-apple-darwin",
        "os": "macos-latest",
        "platform": "--platforms=@build_bazel_apple_support//platforms:macos_x86_64",
    },
    {"triple": "x86_64-unknown-linux-gnu", "os": "ubuntu-latest", "platform": ""},
    {"triple": "aarch64-unknown-linux-gnu", "os": "ubuntu-24.04-arm", "platform": ""},
    {
        "triple": "x86_64-pc-windows-gnullvm",
        "os": "ubuntu-latest",
        "platform": (
            "--platforms=@rules_rs//rs/platforms:x86_64-pc-windows-gnullvm "
            "--extra_toolchains=@llvm//toolchain:all "
            "--@rules_rust//rust/settings:experimental_use_cc_common_link=True"
        ),
    },
]


def matrix(changed, force=False):
    """The matrix include entries for the changed tools (or every tool)."""
    entries = []
    for tool, info in TOOLS.items():
        if not force and tool not in changed:
            continue
        for platform in PLATFORMS:
            entries.append({
                "tool": tool,
                "target": info["target"],
                "triple": platform["triple"],
                "os": platform["os"],
                "platform": platform["platform"],
                "skip": False,
            })
    # GitHub rejects an empty matrix include.
    if not entries:
        entries.append({
            "tool": "none",
            "target": "",
            "triple": "",
            "os": "ubuntu-latest",
            "platform": "",
            "skip": True,
        })
    return entries


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    matrix_parser = commands.add_parser("matrix", help="Print the matrix include JSON.")
    matrix_parser.add_argument("--changed", default="", help="Comma-separated tool keys.")
    matrix_parser.add_argument("--force", action="store_true", help="Include every tool.")
    commands.add_parser("tools", help="Print the tool keys, one per line.")
    commands.add_parser("detect", help="Print 'key binary asset' lines for change detection.")
    args = parser.parse_args()

    if args.command == "matrix":
        changed = {tool for tool in args.changed.split(",") if tool}
        unknown = changed - set(TOOLS)
        if unknown:
            parser.error("unknown tools: %s" % ", ".join(sorted(unknown)))
        print(json.dumps(matrix(changed, args.force), separators=(",", ":")))
    elif args.command == "tools":
        print("\n".join(TOOLS))
    elif args.command == "detect":
        for tool, info in TOOLS.items():
            print("%s %s %s" % (tool, info["binary"], info["asset"]))


if __name__ == "__main__":
    main()
