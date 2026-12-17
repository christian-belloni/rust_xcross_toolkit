"""macOS notarization.

Notarization is non-hermetic (network + Apple credentials), so the action is
marked no-cache/no-remote and targets are expected to be manual.
"""

load("//rust_xcross_toolkit/packaging:providers.bzl", "AppMetadataInfo", "AppPackageInfo")
load("//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")
load("//rust_xcross_toolkit/store:providers.bzl", "StoreCredentialsInfo")
load("//toolchains:packaging_toolchain.bzl", "MACOS_PACKAGING_TOOLCHAIN_TYPE")

def _notarize_impl(ctx):
    package = ctx.attr.package[AppPackageInfo]
    credentials = ctx.attr.credentials[StoreCredentialsInfo]
    if credentials.store != "appstore":
        fail("notarize '%s': credentials are for %s, not appstore" % (
            ctx.label.name,
            credentials.store,
        ))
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
    keychain_profile = credentials.values.get("keychain_profile", "")
    if keychain_profile:
        auth = ["--keychain-profile", keychain_profile]
    else:
        api_key = credentials.files.get("api_key")
        if not api_key:
            fail("notarize '%s': credentials have no api_key" % ctx.label.name)
        auth = ["--key", api_key, "--key-id", credentials.values.get("key_id", "")]
        auth_inputs.append(api_key)
        issuer_id = credentials.values.get("issuer_id", "")
        if issuer_id:
            auth += ["--issuer", issuer_id]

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

    providers = [
        DefaultInfo(files = depset([out])),
        OutputGroupInfo(
            status = depset([status]),
            submission = depset([submission]),
        ),
        AppPackageInfo(artifact = out, metadata = metadata, platform = "macos"),
    ]
    if AppMetadataInfo in ctx.attr.package:
        providers.append(ctx.attr.package[AppMetadataInfo])
    return providers

def _sign_macos_impl(ctx):
    package = ctx.attr.package[AppPackageInfo]
    signing = ctx.attr.signing[SigningInfo]

    if not signing.certificate and not signing.identity:
        fail("sign_macos '%s' requires a certificate or identity in the signing configuration" % ctx.label.name)

    artifact = package.artifact
    extension = "." + artifact.extension if artifact.extension else ""
    out = ctx.actions.declare_file(ctx.label.name + extension)

    args = ctx.actions.args()
    args.add("--input", artifact)
    args.add("--output", out)
    args.add("--identity", signing.identity)
    inputs = [artifact]
    if signing.certificate:
        args.add("--certificate", signing.certificate)
        inputs.append(signing.certificate)
    if signing.password_path:
        args.add("--password-path", signing.password_path)
    if signing.password_env:
        args.add("--password-env", signing.password_env)
    if signing.extra.get("keychain"):
        args.add("--keychain", signing.extra["keychain"])
    if signing.timestamp_url:
        args.add("--timestamp-url", signing.timestamp_url)
    if ctx.file.entitlements:
        args.add("--entitlements", ctx.file.entitlements)
        inputs.append(ctx.file.entitlements)

    ctx.actions.run(
        inputs = inputs,
        executable = ctx.toolchains[MACOS_PACKAGING_TOOLCHAIN_TYPE].codesign,
        arguments = [args],
        outputs = [out],
        mnemonic = "MacosCodesign",
        # Certificates must not reach a remote or disk cache.
        execution_requirements = {
            "no-cache": "1",
            "no-remote": "1",
        },
        use_default_shell_env = True,
        progress_message = "Signing %{label}",
    )

    metadata = dict(package.metadata)
    metadata["signed"] = True

    providers = [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(artifact = out, metadata = metadata, platform = package.platform),
    ]
    if AppMetadataInfo in ctx.attr.package:
        providers.append(ctx.attr.package[AppMetadataInfo])
    return providers

sign_macos = rule(
    implementation = _sign_macos_impl,
    attrs = {
        "entitlements": attr.label(
            allow_single_file = True,
            doc = "Optional entitlements plist to embed.",
        ),
        "package": attr.label(
            doc = "Package to sign (pkg, dmg or app bundle).",
            mandatory = True,
            providers = [AppPackageInfo],
        ),
        "signing": attr.label(
            doc = "Signing credentials.",
            mandatory = True,
            providers = [SigningInfo],
        ),
    },
    doc = "Signs a macOS artifact with the packaging toolchain's codesign wrapper.",
    toolchains = [MACOS_PACKAGING_TOOLCHAIN_TYPE],
)

notarize = rule(
    implementation = _notarize_impl,
    attrs = {
        "credentials": attr.label(
            doc = "App Store Connect credentials (appstore_credentials).",
            mandatory = True,
            providers = [StoreCredentialsInfo],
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
