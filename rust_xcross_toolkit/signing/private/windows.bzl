load("//rust_xcross_toolkit/packaging:providers.bzl", "AppPackageInfo")
load("//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")
load("//toolchains:packaging_toolchain.bzl", "MSIX_TOOLCHAIN_TYPE")

visibility([
    "//docs:__pkg__",
    "//rust_xcross_toolkit/signing:__pkg__",
])

"""MSIX signing rules."""

def _sign_msix_impl(ctx):
    package = ctx.attr.package[AppPackageInfo]
    signing = ctx.attr.signing[SigningInfo]

    if not signing.certificate:
        fail("sign_msix '%s' requires a certificate in the signing configuration" % ctx.label.name)

    out = ctx.actions.declare_file(ctx.label.name + ".msix")

    args = ctx.actions.args()
    args.add("--input", package.artifact)
    args.add("--output", out)
    args.add("--certificate", signing.certificate)
    args.add("--password-env", signing.password_env)
    if signing.password_path:
        args.add("--password-path", signing.password_path)
    if signing.timestamp_url:
        args.add("--timestamp-url", signing.timestamp_url)

    inputs = [package.artifact, signing.certificate]
    if signing.password_file:
        inputs.append(signing.password_file)
    ctx.actions.run(
        inputs = inputs,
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
        use_default_shell_env = True,
    )

    metadata = dict(package.metadata)
    metadata["signed"] = True

    return [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(artifact = out, metadata = metadata, platform = "windows"),
    ]

sign_msix = rule(
    implementation = _sign_msix_impl,
    attrs = {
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
