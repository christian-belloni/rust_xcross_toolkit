load("//toolchains:packaging_toolchain.bzl", "declare_android_packaging_toolchain", "declare_msix_toolchain")
load("//toolchains:prebuilt_toolchains.bzl", "declare_prebuilt_toolchains")

# The portable macOS packaging and store toolchains with prebuilt binaries
# from the toolkit's release assets, one per platform and constrained to it.
# Tagged manual so wildcard builds don't fetch them (they only exist once the
# release is published).
# Register everything with: register_toolchains("//toolchains/portable:all")
declare_prebuilt_toolchains()

# Portable on any host (python/java tools plus the Android SDK toolchain).
declare_msix_toolchain(name = "msix")

declare_android_packaging_toolchain(name = "default_android_packaging")
