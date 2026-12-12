load(":toolchain.bzl", "declare_msix_toolchain")

exports_files([
    "appinstaller.bzl",
    "msix.bzl",
    "msixbundle.bzl",
    "signing.bzl",
    "toolchain.bzl",
])

toolchain_type(
    name = "msix_toolchain_type",
    visibility = ["//visibility:public"],
)

declare_msix_toolchain(name = "default_msix")
