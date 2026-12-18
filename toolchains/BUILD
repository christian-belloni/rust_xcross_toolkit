load(":packaging_toolchain.bzl", "declare_msix_toolchain")
load(":uniffi_toolchain.bzl", "declare_uniffi_toolchain")

# The toolchains are registered by consumers (see the subpackages), so they are
# visible to the subpackages that re-export them.
package(default_visibility = ["//toolchains:__subpackages__"])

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
