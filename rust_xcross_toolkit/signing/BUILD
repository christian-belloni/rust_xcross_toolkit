load("@bazel_skylib//rules:common_settings.bzl", "bool_flag", "string_flag")

exports_files([
    "android.bzl",
    "apple.bzl",
    "config.bzl",
    "extensions.bzl",
    "providers.bzl",
    "windows.bzl",
])

# Set by the `notarize` rule (a transition on its package input), so packaging
# and signing rules can tell that their artifact is headed for notarization.
# Can also be forced: --//rust_xcross_toolkit/signing:notarizing
bool_flag(
    name = "notarizing",
    build_setting_default = False,
    visibility = ["//visibility:public"],
)
