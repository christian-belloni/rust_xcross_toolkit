load(":toolchain.bzl", "declare_store_upload_toolchain")

exports_files([
    "providers.bzl",
    "toolchain.bzl",
    "upload.bzl",
])

toolchain_type(
    name = "store_upload_toolchain_type",
    visibility = ["//visibility:public"],
)

declare_store_upload_toolchain(name = "default_store_upload")
