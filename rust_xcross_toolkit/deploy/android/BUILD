load(":toolchain.bzl", "declare_android_packaging_toolchain")

exports_files([
    "packaging.bzl",
    "signing.bzl",
    "toolchain.bzl",
])

toolchain_type(
    name = "android_packaging_toolchain_type",
    visibility = ["//visibility:public"],
)

declare_android_packaging_toolchain(name = "default_android_packaging")

# For this repository's examples: APK signing tools from the hermetic SDK.
# Consumers bring their own SDK tools instead.
declare_android_packaging_toolchain(
    name = "sdk_android_packaging",
    apksigner = "@androidsdk//:apksigner",
    zipalign = "@androidsdk//:zipalign",
)
