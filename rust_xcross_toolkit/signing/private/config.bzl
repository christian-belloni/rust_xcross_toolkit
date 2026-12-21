"""Shared signing configuration."""

load("@bazel_skylib//rules:common_settings.bzl", "BuildSettingInfo")
load("//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")

visibility([
    "//docs:__pkg__",
    "//rust_xcross_toolkit/signing:__pkg__",
])

def _signing_config_impl(ctx):
    password_file = ctx.file.password_file
    password_path = ctx.attr.password_path or ctx.attr._password_path[BuildSettingInfo].value
    if password_file:
        password_path = password_file.path
    return [SigningInfo(
        certificate = ctx.file.certificate,
        extra = {"keychain": ctx.attr.keychain},
        identity = ctx.attr.identity,
        password_env = ctx.attr.password_env,
        password_file = password_file,
        password_path = password_path,
        platform = ctx.attr.platform,
        timestamp_url = ctx.attr.timestamp_url,
    )]

signing_config = rule(
    implementation = _signing_config_impl,
    attrs = {
        "certificate": attr.label(
            allow_single_file = True,
            doc = "PKCS#12 certificate or platform key material. Omit to use the keychain.",
        ),
        "identity": attr.string(
            doc = "Signing identity, e.g. the certificate subject common name.",
        ),
        "keychain": attr.string(
            doc = "Keychain holding the identity; the default search list when empty.",
        ),
        "password_env": attr.string(
            default = "SIGNING_CERT_PASSWORD",
            doc = "Environment variable holding the certificate password. Pass it with --action_env.",
        ),
        "password_file": attr.label(
            allow_single_file = True,
            doc = "Password file passed as an action input (e.g. from the secret store); overrides password_path.",
        ),
        "password_path": attr.string(
            doc = "Path to a password file read at execution time; overrides the global flag.",
        ),
        "platform": attr.string(
            default = "apple",
            doc = "Target platform (informational).",
            values = ["android", "apple", "windows"],
        ),
        "timestamp_url": attr.string(
            doc = "RFC3161 timestamp server, where supported. No default.",
        ),
        "_password_path": attr.label(
            default = Label("//rust_xcross_toolkit/signing:signing_password_path"),
        ),
    },
    doc = "Declares signing credentials (certificate, identity and password source).",
)
