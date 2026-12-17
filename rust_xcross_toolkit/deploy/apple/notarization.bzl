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
    tool = ctx.toolchains[MACOS_PACKAGING_TOOLCHAIN_TYPE].notarize

    artifact = package.artifact
    extension = ".dmg" if artifact.basename.endswith(".dmg") else ".pkg"
    out = ctx.actions.declare_file(ctx.label.name + extension)
    submission = ctx.actions.declare_file(ctx.label.name + "/submission.json")
    status = ctx.actions.declare_file(ctx.label.name + "/status.json")

    execution_requirements = {
        "no-cache": "1",
        "no-remote": "1",
    }

    auth = []
    auth_inputs = []
    if credentials.keychain_profile:
        auth = ["--keychain-profile", credentials.keychain_profile]
    else:
        auth = ["--key", credentials.api_key, "--key-id", credentials.key_id]
        auth_inputs.append(credentials.api_key)
        if credentials.issuer_id:
            auth += ["--issuer", credentials.issuer_id]

    # 1. Upload the artifact.
    submit_args = ctx.actions.args()
    submit_args.add("submit")
    submit_args.add("--input", artifact)
    submit_args.add("--output", submission)
    submit_args.add_all(auth)
    if ctx.attr.dry_run:
        submit_args.add("--dry-run")
    ctx.actions.run(
        inputs = [artifact] + auth_inputs,
        executable = tool,
        arguments = [submit_args],
        outputs = [submission],
        mnemonic = "MacosNotarizeSubmit",
        execution_requirements = execution_requirements,
        use_default_shell_env = True,
        progress_message = "Submitting %{label} to the notary service",
    )

    # 2. Wait for the notary service.
    wait_args = ctx.actions.args()
    wait_args.add("wait")
    wait_args.add("--submission", submission)
    wait_args.add("--output", status)
    wait_args.add_all(auth)
    if ctx.attr.dry_run:
        wait_args.add("--dry-run")
    ctx.actions.run(
        inputs = [submission] + auth_inputs,
        executable = tool,
        arguments = [wait_args],
        outputs = [status],
        mnemonic = "MacosNotarizeWait",
        execution_requirements = execution_requirements,
        use_default_shell_env = True,
        progress_message = "Waiting for notarization of %{label}",
    )

    # 3. Staple the ticket.
    staple_args = ctx.actions.args()
    staple_args.add("staple")
    staple_args.add("--input", artifact)
    staple_args.add("--output", out)
    staple_args.add("--status", status)
    if not ctx.attr.staple:
        staple_args.add("--no-staple")
    if ctx.attr.dry_run:
        staple_args.add("--dry-run")
    ctx.actions.run(
        inputs = [artifact, status],
        executable = tool,
        arguments = [staple_args],
        outputs = [out],
        mnemonic = "MacosNotarizeStaple",
        execution_requirements = execution_requirements,
        use_default_shell_env = True,
        progress_message = "Stapling notarization ticket to %{label}",
    )

    metadata = dict(package.metadata)
    metadata["notarized"] = not ctx.attr.dry_run

    return [
        DefaultInfo(files = depset([out])),
        OutputGroupInfo(
            status = depset([status]),
            submission = depset([submission]),
        ),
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
