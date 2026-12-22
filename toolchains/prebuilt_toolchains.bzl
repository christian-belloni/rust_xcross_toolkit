"""Per-platform prebuilt toolchains for the portable packaging/store tools.

Each prebuilt binary is downloaded for a specific platform and its toolchain is
constrained to that platform, so remote execution never runs a binary built for
another OS or CPU.
"""

load("//toolchains:packaging_toolchain.bzl", "declare_macos_packaging_toolchain")
load("//toolchains:prebuilt_binaries.bzl", "SUPPORTED_TRIPLES", "platform_repo_name")
load("//toolchains:store_toolchain.bzl", "declare_store_upload_toolchain")

_PLATFORM_CONSTRAINTS = {
    "aarch64-apple-darwin": [
        "@platforms//os:macos",
        "@platforms//cpu:aarch64",
    ],
    "aarch64-unknown-linux-gnu": [
        "@platforms//os:linux",
        "@platforms//cpu:aarch64",
    ],
    "x86_64-apple-darwin": [
        "@platforms//os:macos",
        "@platforms//cpu:x86_64",
    ],
    "x86_64-pc-windows-gnullvm": [
        "@platforms//os:windows",
        "@platforms//cpu:x86_64",
    ],
    "x86_64-unknown-linux-gnu": [
        "@platforms//os:linux",
        "@platforms//cpu:x86_64",
    ],
}

def declare_prebuilt_toolchains():
    """Declares the portable toolchains backed by prebuilt binaries."""
    for triple in SUPPORTED_TRIPLES:
        suffix = triple.replace("-", "_").replace(".", "_")
        constraints = _PLATFORM_CONSTRAINTS[triple]

        declare_macos_packaging_toolchain(
            name = "macos_packaging_" + suffix,
            dmg_pack = "@%s//:dmg_pack" % platform_repo_name("dmg_pack_toolchain", triple),
            exec_compatible_with = constraints,
            notarize = "@%s//:notary" % platform_repo_name("notary_toolchain", triple),
            pkg_pack = "@%s//:pkg_pack" % platform_repo_name("pkg_pack_toolchain", triple),
            staple = "@rules_apple_codesign//:rcodesign",
            tags = ["manual"],
        )
        declare_store_upload_toolchain(
            name = "store_upload_" + suffix,
            exec_compatible_with = constraints,
            tags = ["manual"],
            upload = "@%s//:store_upload" % platform_repo_name("store_upload_toolchain", triple),
        )
