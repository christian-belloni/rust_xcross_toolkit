"""Apple packaging adapters.

`rules_apple` already builds, signs and archives the `.ipa`, and a
`macos_application` archive is a `.zip` of the signed `.app`; these rules
normalize the outputs into `AppPackageInfo`.

pkgbuild, productbuild and hdiutil are macOS only, so the macOS toolchain is
exec-constrained to macOS.
"""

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

def _macos_pkg_impl(ctx):
    bundle = ctx.attr.application[AppleBundleInfo]
    archive = bundle.archive
    out = ctx.actions.declare_file(ctx.label.name + ".pkg")

    args = ctx.actions.args()
    args.add("--archive", archive)
    args.add("--output", out)
    if ctx.attr.identifier:
        args.add("--identifier", ctx.attr.identifier)
    if ctx.attr.version:
        args.add("--version", ctx.attr.version)
    args.add("--install-location", ctx.attr.install_location)
    args.add("--verify", ctx.attr.verify)

    inputs = [archive]
    execution_requirements = {}
    if ctx.attr.signing:
        signing = ctx.attr.signing[SigningInfo]
        if not signing.identity:
            fail("macos_pkg '%s': signing identity is required" % ctx.label.name)
        args.add("--sign-identity", signing.identity)
        args.add("--password-env", signing.password_env)
        if signing.certificate:
            args.add("--certificate", signing.certificate)
            inputs.append(signing.certificate)
        if signing.password_path:
            args.add("--password-path", signing.password_path)
        if signing.extra.get("keychain"):
            args.add("--keychain", signing.extra["keychain"])
        execution_requirements = {"no-cache": "1", "no-remote": "1"}

    if ctx.attr.application_signing:
        app_signing = ctx.attr.application_signing[SigningInfo]
        if not app_signing.identity:
            fail("macos_pkg '%s': application signing identity is required" % ctx.label.name)
        args.add("--app-sign-identity", app_signing.identity)
        args.add("--app-password-env", app_signing.password_env)
        if app_signing.certificate:
            args.add("--app-certificate", app_signing.certificate)
            inputs.append(app_signing.certificate)
        if app_signing.password_path:
            args.add("--app-password-path", app_signing.password_path)
        if app_signing.extra.get("keychain"):
            args.add("--keychain", app_signing.extra["keychain"])
        execution_requirements = {"no-cache": "1", "no-remote": "1"}

    ctx.actions.run(
        inputs = inputs,
        executable = ctx.toolchains[MACOS_PACKAGING_TOOLCHAIN_TYPE].pkg_pack,
        arguments = [args],
        outputs = [out],
        mnemonic = "MacosPkg",
        use_default_shell_env = True,
        execution_requirements = execution_requirements,
        progress_message = "Building macOS installer for %{label}",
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
    },
    doc = "Builds a macOS installer package (.pkg) from a macos_application.",
    toolchains = [MACOS_PACKAGING_TOOLCHAIN_TYPE],
)

def _macos_dmg_impl(ctx):
    archive = ctx.attr.application[AppleBundleInfo].archive
    out = ctx.actions.declare_file(ctx.label.name + ".dmg")

    args = ctx.actions.args()
    args.add("--archive", archive)
    args.add("--output", out)
    args.add("--volume-name", ctx.attr.volume_name)

    ctx.actions.run(
        inputs = [archive],
        executable = ctx.toolchains[MACOS_PACKAGING_TOOLCHAIN_TYPE].dmg_pack,
        arguments = [args],
        outputs = [out],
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
        "volume_name": attr.string(
            default = "Install",
            doc = "Disk image volume name.",
        ),
    },
    doc = "Builds a macOS disk image (.dmg) from a macos_application.",
    toolchains = [MACOS_PACKAGING_TOOLCHAIN_TYPE],
)
