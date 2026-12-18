load("//toolchains:packaging_toolchain.bzl", "declare_android_packaging_toolchain", "declare_macos_packaging_toolchain", "declare_msix_toolchain")
load("//toolchains:store_toolchain.bzl", "declare_store_upload_toolchain")

# The portable macOS packaging toolchain with tools built from source.
# Register everything with: register_toolchains("//toolchains/portable_source_built:all")
declare_macos_packaging_toolchain(
    name = "macos_packaging",
    codesign = "//tools/codesign:portable",
    dmg_pack = "//tools/dmg_pack:dmg_pack",
    notarize = "//tools/notary:notary",
    pkg_pack = "//tools/pkg_pack:pkg_pack",
    staple = "@rcodesign//:rcodesign",
)

# Source-built variant, used by this repository's own builds (see .bazelrc).
declare_store_upload_toolchain(
    name = "source_built_store_upload",
    upload = "//tools/store_upload:store_upload",
)

# Portable on any host (python/java tools plus the Android SDK toolchain).
declare_msix_toolchain(name = "msix")

declare_android_packaging_toolchain(name = "default_android_packaging")
