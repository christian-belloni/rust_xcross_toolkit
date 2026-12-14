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

# Optional, non-hermetic signtool-backed signer. Register this instead of
# default_msix (e.g. via --extra_toolchains) if you need signtool.
declare_msix_toolchain(
    name = "signtool_msix",
    sign = "//tools/msix_sign:signtool_signer",
)
