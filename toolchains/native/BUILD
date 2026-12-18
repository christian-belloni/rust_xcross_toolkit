load("//toolchains:packaging_toolchain.bzl", "declare_macos_packaging_toolchain")
load("//toolchains:store_toolchain.bzl", "declare_store_upload_toolchain")

# The native macOS packaging toolchain: Apple's codesign and the host
# pkgbuild/productbuild/hdiutil.
# Register it with: register_toolchains("//toolchains/native:all")
declare_macos_packaging_toolchain(
    name = "macos_packaging",
    codesign = "//tools/codesign:native",
    exec_compatible_with = ["@platforms//os:macos"],
)

declare_store_upload_toolchain(
    name = "default_store_upload",
    tags = ["manual"],
    upload = "@store_upload_toolchain//:store_upload",
)
