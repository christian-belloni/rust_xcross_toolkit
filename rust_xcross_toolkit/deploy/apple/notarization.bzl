"""macOS notarization.

Notarization is non-hermetic (network + Apple credentials), so the action is
marked no-cache/no-remote and targets are expected to be manual.
"""

load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo")
load(":toolchain.bzl", "MACOS_PACKAGING_TOOLCHAIN_TYPE")

NotaryCredentialsInfo = provider(
    doc = "App Store Connect credentials used for notarization.",
    fields = {
        "api_key": "File or None: the .p8 private key",
        "issuer_id": "str: API issuer id (empty for individual keys)",
        "key_id": "str: API key id",
        "keychain_profile": "str: notarytool keychain profile (alternative to the key)",
    },
)

def _notary_credentials_impl(ctx):
    if not ctx.file.api_key and not ctx.attr.keychain_profile:
        fail("notary_credentials '%s' needs api_key or keychain_profile" % ctx.label.name)
    return [NotaryCredentialsInfo(
        api_key = ctx.file.api_key,
        issuer_id = ctx.attr.issuer_id,
        key_id = ctx.attr.key_id,
        keychain_profile = ctx.attr.keychain_profile,
    )]

notary_credentials = rule(
    implementation = _notary_credentials_impl,
    attrs = {
        "api_key": attr.label(
            allow_single_file = True,
            doc = "App Store Connect API key (.p8).",
        ),
        "issuer_id": attr.string(
            doc = "API issuer id; leave empty for individual API keys.",
        ),
        "key_id": attr.string(
            doc = "API key id.",
        ),
        "keychain_profile": attr.string(
            doc = "notarytool keychain profile, created with 'notarytool store-credentials'.",
        ),
    },
    doc = "Declares App Store Connect credentials for notarization.",
)

def _notarize_impl(ctx):
    package = ctx.attr.package[AppPackageInfo]
    credentials = ctx.attr.credentials[NotaryCredentialsInfo]

    artifact = package.artifact
    extension = ".dmg" if artifact.basename.endswith(".dmg") else ".pkg"
    out = ctx.actions.declare_file(ctx.label.name + extension)

    args = ctx.actions.args()
    args.add("--input", artifact)
    args.add("--output", out)
    inputs = [artifact]
    if credentials.keychain_profile:
        args.add("--keychain-profile", credentials.keychain_profile)
    else:
        args.add("--key", credentials.api_key)
        args.add("--key-id", credentials.key_id)
        if credentials.issuer_id:
            args.add("--issuer", credentials.issuer_id)
        inputs.append(credentials.api_key)
    if ctx.attr.staple:
        args.add("--staple")
    if ctx.attr.dry_run:
        args.add("--dry-run")

    ctx.actions.run(
        inputs = inputs,
        executable = ctx.toolchains[MACOS_PACKAGING_TOOLCHAIN_TYPE].notarize,
        arguments = [args],
        outputs = [out],
        mnemonic = "MacosNotarize",
        execution_requirements = {
            "no-cache": "1",
            "no-remote": "1",
        },
        use_default_shell_env = True,
        progress_message = "Notarizing %{label}",
    )

    metadata = dict(package.metadata)
    metadata["notarized"] = not ctx.attr.dry_run

    return [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(artifact = out, metadata = metadata, platform = "macos"),
    ]

notarize = rule(
    implementation = _notarize_impl,
    attrs = {
        "credentials": attr.label(
            doc = "Notarization credentials.",
            mandatory = True,
            providers = [NotaryCredentialsInfo],
        ),
        "dry_run": attr.bool(
            default = False,
            doc = "Copy the artifact without notarizing (tests without credentials).",
        ),
        "package": attr.label(
            doc = ".pkg or .dmg to notarize.",
            mandatory = True,
            providers = [AppPackageInfo],
        ),
        "staple": attr.bool(
            default = True,
            doc = "Staple and validate the notarization ticket.",
        ),
    },
    doc = "Notarizes and (by default) staples a macOS package.",
    toolchains = [MACOS_PACKAGING_TOOLCHAIN_TYPE],
)
