load("//toolchains:packaging_toolchain.bzl", "declare_android_packaging_toolchain", "declare_macos_packaging_toolchain", "declare_msix_toolchain")
load("//toolchains:store_toolchain.bzl", "declare_store_upload_toolchain")

# The native macOS packaging toolchain: the host pkgbuild/productbuild/hdiutil
# and notarytool (codesigning itself is rcodesign via rules_apple_codesign).
# Register everything with: register_toolchains("//toolchains/native:all")
declare_macos_packaging_toolchain(
    name = "macos_packaging",
    exec_compatible_with = ["@platforms//os:macos"],
)

declare_store_upload_toolchain(
    name = "store_upload",
    # The prebuilt binary is the host macOS one.
    exec_compatible_with = ["@platforms//os:macos"],
    tags = ["manual"],
    upload = "@store_upload_toolchain//:store_upload",
)

# Portable on any host (the Android SDK toolchain).
declare_android_packaging_toolchain(name = "android_packaging")

# Optional, non-hermetic signtool-backed signer (Windows host tool). Exec-
# constrained to Windows, so the portable jsign signer stays the default
# elsewhere; register it explicitly to prefer it on Windows too.
declare_msix_toolchain(
    name = "msix",
    exec_compatible_with = ["@platforms//os:windows"],
    sign = "//tools/msix_sign:signtool_signer",
)
