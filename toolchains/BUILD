load(":toolchain.bzl", "declare_uniffi_toolchain")

exports_files(["toolchain.bzl"])

toolchain_type(
    name = "uniffi_toolchain_type",
    visibility = ["//visibility:public"],
)

declare_uniffi_toolchain(
    name = "default_uniffi",
    uniffi_bindgen = "//tools/uniffi_bindgen:uniffi_bindgen",
)
