"""MSIX signing configuration and rules."""

load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo", "SigningInfo")
load(":toolchain.bzl", "MSIX_TOOLCHAIN_TYPE")

def _signing_config_impl(ctx):
    return [SigningInfo(
        certificate = ctx.file.certificate,
        extra = {},
        identity = ctx.attr.identity,
        password_env = ctx.attr.password_env,
        platform = "windows",
        timestamp_url = ctx.attr.timestamp_url,
    )]

signing_config = rule(
    implementation = _signing_config_impl,
    attrs = {
        "certificate": attr.label(
            allow_single_file = True,
            doc = "PKCS#12 certificate used to sign the package.",
            mandatory = True,
        ),
        "identity": attr.string(
            doc = "Certificate subject/identity for tooling that needs it.",
        ),
        "password_env": attr.string(
            default = "MSIX_CERT_PASSWORD",
            doc = "Environment variable holding the certificate password. Pass it to the action with --action_env.",
        ),
        "timestamp_url": attr.string(
            doc = "RFC3161 timestamp server. No default; leave empty to skip timestamping.",
        ),
    },
    doc = "Declares MSIX signing credentials.",
)

def _sign_msix_impl(ctx):
    package = ctx.attr.package[AppPackageInfo]
    signing = ctx.attr.signing[SigningInfo]

    out = ctx.actions.declare_file(ctx.label.name + ".msix")

    args = ctx.actions.args()
    args.add("--input", package.artifact)
    args.add("--output", out)
    args.add("--certificate", signing.certificate)
    args.add("--password-env", signing.password_env)
    if signing.timestamp_url:
        args.add("--timestamp-url", signing.timestamp_url)
    if ctx.attr.dry_run:
        args.add("--dry-run")

    ctx.actions.run(
        inputs = [package.artifact, signing.certificate],
        executable = ctx.toolchains[MSIX_TOOLCHAIN_TYPE].sign,
        arguments = [args],
        outputs = [out],
        mnemonic = "MsixSign",
        # Certificates must not reach a remote or disk cache.
        execution_requirements = {
            "no-cache": "1",
            "no-remote": "1",
        },
        progress_message = "Signing MSIX for %{label}",
    )

    metadata = dict(package.metadata)
    metadata["signed"] = not ctx.attr.dry_run

    return [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(artifact = out, metadata = metadata, platform = "windows"),
    ]

sign_msix = rule(
    implementation = _sign_msix_impl,
    attrs = {
        "dry_run": attr.bool(
            default = False,
            doc = "Copy the package instead of signing it (tests without signing tools).",
        ),
        "package": attr.label(
            doc = "Package to sign.",
            mandatory = True,
            providers = [AppPackageInfo],
        ),
        "signing": attr.label(
            doc = "Signing credentials.",
            mandatory = True,
            providers = [SigningInfo],
        ),
    },
    doc = "Signs an MSIX package with the toolchain's signer.",
    toolchains = [MSIX_TOOLCHAIN_TYPE],
)
