load("//toolchains:packaging_toolchain.bzl", "declare_android_packaging_toolchain", "declare_macos_packaging_toolchain", "declare_msix_toolchain")
load("//toolchains:store_toolchain.bzl", "declare_store_upload_toolchain")

# The portable macOS packaging toolchain with prebuilt binaries from the
# toolkit's release assets. Tagged manual so wildcard builds don't fetch them
# (they only exist once the release is published).
# Register everything with: register_toolchains("//toolchains/portable:all")
declare_macos_packaging_toolchain(
    name = "macos_packaging",
    codesign = "//tools/codesign:portable",
    dmg_pack = "@dmg_pack_toolchain//:dmg_pack",
    notarize = "@notary_toolchain//:notary",
    pkg_pack = "@pkg_pack_toolchain//:pkg_pack",
    staple = "@rcodesign//:rcodesign",
    tags = ["manual"],
)

declare_store_upload_toolchain(
    name = "default_store_upload",
    tags = ["manual"],
    upload = "@store_upload_toolchain//:store_upload",
)

# Portable on any host (python/java tools plus the Android SDK toolchain).
declare_msix_toolchain(name = "msix")

declare_android_packaging_toolchain(name = "default_android_packaging")
