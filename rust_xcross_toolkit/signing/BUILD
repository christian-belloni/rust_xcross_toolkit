load("@bazel_skylib//rules:common_settings.bzl", "string_flag")

exports_files([
    "android.bzl",
    "apple.bzl",
    "config.bzl",
    "extensions.bzl",
    "providers.bzl",
    "rcodesign_repository.bzl",
    "windows.bzl",
])

# Path to a file containing the signing password. It is read at execution time
# so rotating the secret does not invalidate the action cache.
string_flag(
    name = "signing_password_path",
    build_setting_default = "",
    visibility = ["//visibility:public"],
)
