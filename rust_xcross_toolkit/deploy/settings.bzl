"""Build settings for the deployment rules."""

load("@bazel_skylib//rules:common_settings.bzl", "string_flag")

# Path to a file containing the signing password. Read at execution time so
# rotating the secret does not invalidate the action cache.
string_flag(
    name = "signing_password_path",
    build_setting_default = "",
    visibility = ["//visibility:public"],
)
