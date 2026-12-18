load(
    ":packaging_toolchain.bzl",
    "declare_android_packaging_toolchain",
    "declare_macos_packaging_toolchain",
    "declare_msix_toolchain",
)
load(":store_toolchain.bzl", "declare_store_upload_toolchain")
load(":uniffi_toolchain.bzl", "declare_uniffi_toolchain")

exports_files([
    "packaging_toolchain.bzl",
    "prebuilt_binaries.bzl",
    "store_toolchain.bzl",
    "uniffi_toolchain.bzl",
])

toolchain_type(
    name = "uniffi_toolchain_type",
    visibility = ["//visibility:public"],
)

toolchain_type(
    name = "msix_toolchain_type",
    visibility = ["//visibility:public"],
)

toolchain_type(
    name = "android_packaging_toolchain_type",
    visibility = ["//visibility:public"],
)

toolchain_type(
    name = "macos_packaging_toolchain_type",
    visibility = ["//visibility:public"],
)

toolchain_type(
    name = "store_upload_toolchain_type",
    visibility = ["//visibility:public"],
)

# Not registered: .bazelrc selects it with --extra_toolchains for this
# repository, while consumers get the prebuilt toolchain by default.
declare_uniffi_toolchain(
    name = "source_built_uniffi_toolchain",
    uniffi_bindgen = "//tools/uniffi_bindgen:uniffi_bindgen",
)

declare_msix_toolchain(name = "default_msix")

# Optional, non-hermetic signtool-backed signer. Register this instead of
# default_msix (e.g. via --extra_toolchains) if you need signtool.
declare_msix_toolchain(
    name = "signtool_msix",
    sign = "//tools/msix_sign:signtool_signer",
)

declare_android_packaging_toolchain(name = "default_android_packaging")

declare_macos_packaging_toolchain(
    name = "default_macos_packaging",
    codesign = "//tools/codesign:native",
    exec_compatible_with = ["@platforms//os:macos"],
)

# Portable default: prebuilt pkg_pack and dmg_pack from the toolkit's release
# assets. Tagged manual so wildcard builds don't fetch the binaries (they only
# exist once the release is published).
declare_macos_packaging_toolchain(
    name = "portable_macos_packaging",
    codesign = "//tools/codesign:portable",
    dmg_pack = "@dmg_pack_toolchain//:dmg_pack",
    pkg_pack = "@pkg_pack_toolchain//:pkg_pack",
    tags = ["manual"],
)

# Source-built variant, used by this repository's own builds (see .bazelrc).
declare_macos_packaging_toolchain(
    name = "portable_source_built_toolchain",
    codesign = "//tools/codesign:portable",
    dmg_pack = "//tools/dmg_pack:dmg_pack",
    pkg_pack = "//tools/pkg_pack:pkg_pack",
)

declare_store_upload_toolchain(
    name = "default_store_upload",
    tags = ["manual"],
    upload = "@store_upload_toolchain//:store_upload",
)

# Source-built variant, used by this repository's own builds (see .bazelrc).
declare_store_upload_toolchain(
    name = "source_built_store_upload",
    upload = "//tools/store_upload:store_upload",
)
