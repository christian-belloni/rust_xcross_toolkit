load(":toolchain.bzl", "declare_macos_packaging_toolchain")

exports_files([
    "macos.bzl",
    "notarization.bzl",
    "packaging.bzl",
    "toolchain.bzl",
])

toolchain_type(
    name = "macos_packaging_toolchain_type",
    visibility = ["//visibility:public"],
)

declare_macos_packaging_toolchain(name = "default_macos_packaging")
