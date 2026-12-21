"""Implementation of the apple packaging rules."""

load("@bazel_skylib//rules:common_settings.bzl", "BuildSettingInfo")
load("@rules_apple//apple:providers.bzl", "AppleBundleInfo")
load("//rust_xcross_toolkit/packaging:providers.bzl", "AppMetadataInfo", "AppPackageInfo")
load("//rust_xcross_toolkit/signing:providers.bzl", "SigningInfo")
load("//toolchains:packaging_toolchain.bzl", "MACOS_PACKAGING_TOOLCHAIN_TYPE")

def _ios_package_impl(ctx):
    bundle = ctx.attr.application[AppleBundleInfo]
    ipa = bundle.archive

    groups = {"ipa": depset([ipa])}
    outputs = [ipa]
    if ctx.attr.verify:
        stamp = ctx.actions.declare_file(ctx.label.name + "/verified.stamp")
        args = ctx.actions.args()
        args.add("--ipa", ipa)
        args.add("--stamp", stamp)
        ctx.actions.run(
            inputs = [ipa],
            executable = ctx.attr._ipa_verify[DefaultInfo].files_to_run,
            arguments = [args],
            outputs = [stamp],
            mnemonic = "IpaVerify",
            progress_message = "Verifying IPA for %{label}",
        )
        groups["verified"] = depset([stamp])
        outputs.append(stamp)
    if ctx.attr.dsyms:
        dsyms = getattr(ctx.attr.application[OutputGroupInfo], "dsyms", None)
        if dsyms == None:
            fail("%s does not produce a dsyms output group" % ctx.attr.application.label)
        groups["dsyms"] = dsyms

    return [
        DefaultInfo(files = depset(outputs)),
        OutputGroupInfo(**groups),
        AppMetadataInfo(
            entitlements = bundle.entitlements,
            identity = bundle.bundle_id,
            manifest = None,
        ),
        AppPackageInfo(
            artifact = ipa,
            metadata = {
                "artifact_kind": "ipa",
                "identity": bundle.bundle_id,
                "minimum_os_version": bundle.minimum_os_version,
                "platform_type": bundle.platform_type,
            },
            platform = "ios",
        ),
    ]

ios_package = rule(
    implementation = _ios_package_impl,
    attrs = {
        "application": attr.label(
            doc = "ios_application target.",
            mandatory = True,
            providers = [AppleBundleInfo],
        ),
        "dsyms": attr.bool(
            default = False,
            doc = "Expose the dSYM archive in the dsyms output group.",
        ),
        "verify": attr.bool(
            default = True,
            doc = "Verify the IPA structure as part of the build.",
        ),
        "_ipa_verify": attr.label(
            cfg = "exec",
            default = Label("//tools/ipa_verify:ipa_verify"),
            executable = True,
        ),
    },
    doc = "Exposes the signed IPA from ios_application as AppPackageInfo.",
)

def _codesign_args(ctx, args, signing, inputs):
    """Adds the normalized codesign wrapper arguments for a SigningInfo."""
    args.add("--identity", signing.identity)
    if signing.certificate:
        args.add("--certificate", signing.certificate)
        inputs.append(signing.certificate)
    if signing.password_path:
        args.add("--password-path", signing.password_path)
    if signing.password_file:
        inputs.append(signing.password_file)
    if signing.password_env:
        args.add("--password-env", signing.password_env)
    if signing.extra.get("keychain"):
        args.add("--keychain", signing.extra["keychain"])
    if signing.timestamp_url:
        args.add("--timestamp-url", signing.timestamp_url)
    if ctx.attr._notarizing[BuildSettingInfo].value:
        args.add("--notarization")

def _extract_payload(ctx, toolchain, archive):
    """Extracts the .app payload from the rules_apple archive."""
    payload = ctx.actions.declare_directory(ctx.label.name + "/payload")
    args = ctx.actions.args()
    args.add("--archive", archive.path)
    args.add("--payload-dir", payload.path)
    ctx.actions.run(
        inputs = [archive],
        executable = toolchain.pkg_pack,
        arguments = [args],
        outputs = [payload],
        mnemonic = "MacosPayloadExtract",
        use_default_shell_env = True,
        progress_message = "Extracting macOS application for %{label}",
    )
    return payload

def _sign_payload(ctx, toolchain, payload, signing):
    """Re-signs the payload through the toolchain's codesign wrapper."""
    if not signing.identity:
        fail("%s: application signing identity is required" % ctx.label.name)
    signed = ctx.actions.declare_directory(ctx.label.name + "/payload_signed")
    args = ctx.actions.args()
    args.add("--input", payload.path)
    args.add("--output", signed.path)
    inputs = [payload]
    _codesign_args(ctx, args, signing, inputs)
    ctx.actions.run(
        inputs = inputs,
        executable = toolchain.codesign,
        arguments = [args],
        outputs = [signed],
        mnemonic = "MacosCodesignPayload",
        use_default_shell_env = True,
        execution_requirements = {"no-cache": "1", "no-remote": "1"},
        progress_message = "Signing macOS application for %{label}",
    )
    return signed

def _verify_payload(ctx, toolchain, payload, verify):
    """Verifies the payload through the wrapper and returns the stamp (or None)."""
    if verify == "none":
        return None
    stamp = ctx.actions.declare_file(ctx.label.name + "/verified.stamp")
    args = ctx.actions.args()
    args.add("--input", payload.path)
    args.add("--verify", verify)
    args.add("--stamp", stamp.path)
    ctx.actions.run(
        inputs = [payload],
        executable = toolchain.codesign,
        arguments = [args],
        outputs = [stamp],
        mnemonic = "MacosCodesignVerify",
        use_default_shell_env = True,
        progress_message = "Verifying macOS application signature for %{label}",
    )
    return stamp

def _macos_pkg_impl(ctx):
    bundle = ctx.attr.application[AppleBundleInfo]
    archive = bundle.archive
    toolchain = ctx.toolchains[MACOS_PACKAGING_TOOLCHAIN_TYPE]
    out = ctx.actions.declare_file(ctx.label.name + ".pkg")

    # 1. Unpack the .app payload from the rules_apple archive.
    payload = _extract_payload(ctx, toolchain, archive)

    # 2. Optionally re-sign the payload.
    signed = payload
    if ctx.attr.application_signing:
        signed = _sign_payload(ctx, toolchain, payload, ctx.attr.application_signing[SigningInfo])

    # 3. Verify through the same wrapper, so either backend works.
    # The stamp is not a rule output, so it is wired into the next action to
    # make sure verification actually runs.
    verify_inputs = []
    stamp = _verify_payload(ctx, toolchain, signed, ctx.attr.verify)
    if stamp:
        verify_inputs = [stamp]

    # 4. Assemble the product archive; signing the .pkg is a separate action.
    product_signing = ctx.attr.signing
    unsigned = out
    if product_signing:
        unsigned = ctx.actions.declare_file(ctx.label.name + "/unsigned.pkg")
    work = ctx.actions.declare_directory(ctx.label.name + "/pkg_work")
    assemble_args = ctx.actions.args()
    assemble_args.add("--payload-dir", signed.path)
    assemble_args.add("--work-dir", work.path)
    assemble_args.add("--output", unsigned.path)
    if ctx.attr.identifier:
        assemble_args.add("--identifier", ctx.attr.identifier)
    if ctx.attr.version:
        assemble_args.add("--version", ctx.attr.version)
    assemble_args.add("--install-location", ctx.attr.install_location)
    ctx.actions.run(
        inputs = [signed] + verify_inputs,
        executable = toolchain.pkg_pack,
        arguments = [assemble_args],
        outputs = [unsigned, work],
        mnemonic = "MacosPkgAssemble",
        use_default_shell_env = True,
        progress_message = "Assembling macOS installer for %{label}",
    )

    # 5. Optionally sign the product archive.
    if product_signing:
        signing = product_signing[SigningInfo]
        if not signing.identity:
            fail("macos_pkg '%s': signing identity is required" % ctx.label.name)
        product_args = ctx.actions.args()
        product_args.add("--input", unsigned.path)
        product_args.add("--output", out.path)
        product_inputs = [unsigned]
        _codesign_args(ctx, product_args, signing, product_inputs)
        ctx.actions.run(
            inputs = product_inputs,
            executable = toolchain.codesign,
            arguments = [product_args],
            outputs = [out],
            mnemonic = "MacosCodesignPkg",
            use_default_shell_env = True,
            execution_requirements = {"no-cache": "1", "no-remote": "1"},
            progress_message = "Signing macOS installer for %{label}",
        )

    return [
        DefaultInfo(files = depset([out])),
        AppMetadataInfo(
            entitlements = bundle.entitlements,
            identity = ctx.attr.identifier or bundle.bundle_id,
            manifest = None,
        ),
        AppPackageInfo(
            artifact = out,
            metadata = {
                "artifact_kind": "pkg",
                "identity": ctx.attr.identifier or bundle.bundle_id,
                "version": ctx.attr.version,
            },
            platform = "macos",
        ),
    ]

macos_pkg = rule(
    implementation = _macos_pkg_impl,
    attrs = {
        "application": attr.label(
            doc = "macos_application target.",
            mandatory = True,
            providers = [AppleBundleInfo],
        ),
        "application_signing": attr.label(
            doc = "Optional Developer ID Application credentials to re-sign the payload.",
            providers = [SigningInfo],
        ),
        "identifier": attr.string(
            doc = "Installer package identifier; defaults to the app's bundle id.",
        ),
        "install_location": attr.string(
            default = "/Applications",
            doc = "Installation directory.",
        ),
        "verify": attr.string(
            default = "signature",
            doc = "Codesign checks: none, signature, or notarization (Developer ID, timestamp, hardened runtime).",
            values = ["none", "signature", "notarization"],
        ),
        "signing": attr.label(
            doc = "Optional installer signing credentials (Developer ID Installer).",
            providers = [SigningInfo],
        ),
        "version": attr.string(
            doc = "Installer package version; defaults to the app's version.",
        ),
        "_notarizing": attr.label(
            default = Label("//rust_xcross_toolkit/signing:notarizing"),
        ),
    },
    doc = "Builds a macOS installer package (.pkg) from a macos_application.",
    toolchains = [MACOS_PACKAGING_TOOLCHAIN_TYPE],
)

def _macos_dmg_impl(ctx):
    bundle = ctx.attr.application[AppleBundleInfo]
    archive = bundle.archive
    toolchain = ctx.toolchains[MACOS_PACKAGING_TOOLCHAIN_TYPE]
    out = ctx.actions.declare_file(ctx.label.name + ".dmg")

    args = ctx.actions.args()
    inputs = [archive]
    if ctx.attr.application_signing:
        # Same flow as macos_pkg: unpack, re-sign the payload, then package it.
        payload = _extract_payload(ctx, toolchain, archive)
        payload = _sign_payload(
            ctx,
            toolchain,
            payload,
            ctx.attr.application_signing[SigningInfo],
        )
        args.add("--payload-dir", payload.path)
        inputs = [payload]
    else:
        args.add("--archive", archive.path)
    args.add("--output", out)
    args.add("--volume-name", ctx.attr.volume_name)
    work = ctx.actions.declare_directory(ctx.label.name + "/dmg_work")
    args.add("--work-dir", work.path)

    ctx.actions.run(
        inputs = inputs,
        executable = toolchain.dmg_pack,
        arguments = [args],
        outputs = [out, work],
        mnemonic = "MacosDmg",
        use_default_shell_env = True,
        progress_message = "Building macOS disk image for %{label}",
    )

    return [
        DefaultInfo(files = depset([out])),
        AppMetadataInfo(
            entitlements = ctx.attr.application[AppleBundleInfo].entitlements,
            identity = ctx.attr.application[AppleBundleInfo].bundle_id,
            manifest = None,
        ),
        AppPackageInfo(
            artifact = out,
            metadata = {
                "artifact_kind": "dmg",
                "identity": ctx.attr.application[AppleBundleInfo].bundle_id,
            },
            platform = "macos",
        ),
    ]

macos_dmg = rule(
    implementation = _macos_dmg_impl,
    attrs = {
        "application": attr.label(
            doc = "macos_application target.",
            mandatory = True,
            providers = [AppleBundleInfo],
        ),
        "application_signing": attr.label(
            doc = "Optional Developer ID Application credentials to re-sign the payload.",
            providers = [SigningInfo],
        ),
        "volume_name": attr.string(
            default = "Install",
            doc = "Disk image volume name.",
        ),
        "_notarizing": attr.label(
            default = Label("//rust_xcross_toolkit/signing:notarizing"),
        ),
    },
    doc = "Builds a macOS disk image (.dmg) from a macos_application.",
    toolchains = [MACOS_PACKAGING_TOOLCHAIN_TYPE],
)

visibility([
    "//docs:__pkg__",
    "//rust_xcross_toolkit/packaging:__pkg__",
])
