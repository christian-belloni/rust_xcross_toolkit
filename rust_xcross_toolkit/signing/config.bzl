"""Shared signing configuration."""

load("@bazel_skylib//rules:common_settings.bzl", "BuildSettingInfo")
load("//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")

def _signing_config_impl(ctx):
    return [SigningInfo(
        certificate = ctx.file.certificate,
        extra = {"keychain": ctx.attr.keychain},
        identity = ctx.attr.identity,
        password_env = ctx.attr.password_env,
        password_path = ctx.attr.password_path or ctx.attr._password_path[BuildSettingInfo].value,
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
