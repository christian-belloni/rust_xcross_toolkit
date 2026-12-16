"""Shared signing configuration."""

load("//rust_xcross_toolkit/deploy:providers.bzl", "SigningInfo")

def _signing_config_impl(ctx):
    return [SigningInfo(
        certificate = ctx.file.certificate,
        extra = {},
        identity = ctx.attr.identity,
        password_env = ctx.attr.password_env,
        platform = ctx.attr.platform,
        timestamp_url = ctx.attr.timestamp_url,
    )]

signing_config = rule(
    implementation = _signing_config_impl,
    attrs = {
        "certificate": attr.label(
            allow_single_file = True,
            doc = "PKCS#12 certificate or platform key material.",
            mandatory = True,
        ),
        "identity": attr.string(
            doc = "Signing identity, e.g. the certificate subject common name.",
        ),
        "password_env": attr.string(
            default = "SIGNING_CERT_PASSWORD",
            doc = "Environment variable holding the certificate password. Pass it with --action_env.",
        ),
        "platform": attr.string(
            default = "apple",
            doc = "Target platform (informational).",
            values = ["android", "apple", "windows"],
        ),
        "timestamp_url": attr.string(
            doc = "RFC3161 timestamp server, where supported. No default.",
        ),
    },
    doc = "Declares signing credentials (certificate, identity and password source).",
)
