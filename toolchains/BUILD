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

declare_uniffi_toolchain(
    name = "default_uniffi",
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

# For this repository's examples: APK signing tools from the hermetic SDK.
# Consumers bring their own SDK tools instead.
declare_android_packaging_toolchain(
    name = "sdk_android_packaging",
    apksigner = "@androidsdk//:apksigner",
    zipalign = "@androidsdk//:zipalign",
)

declare_macos_packaging_toolchain(name = "default_macos_packaging")

declare_store_upload_toolchain(name = "default_store_upload")
