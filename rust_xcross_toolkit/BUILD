exports_files([
    "defs.bzl",
    "kotlin.bzl",
    "providers.bzl",
    "swift.bzl",
    "uniffi_library.bzl",
])

# The hermetic LLVM C++ toolchain reports an unversioned target triple
# (`arm64-apple-macos`). Swift needs a deployment target, so the Swift adapter
# selects on these settings to add one for macOS targets.
config_setting(
    name = "macos_aarch64",
    constraint_values = [
        "@platforms//cpu:aarch64",
        "@platforms//os:macos",
    ],
)

config_setting(
    name = "macos_x86_64",
    constraint_values = [
        "@platforms//cpu:x86_64",
        "@platforms//os:macos",
    ],
)
