"""macOS packaging rules: `.pkg` installers and `.dmg` disk images.

They consume a `macos_application` directly; its archive is a `.zip` of the
signed `.app`. The underlying pkgbuild/productbuild/hdiutil tools are
macOS-only, so the toolchain is exec-constrained for now. Cross-platform
alternatives (for example a xar-based package writer) can replace the tools in
the toolchain later.
"""

load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo", "SigningInfo")
load(":toolchain.bzl", "MACOS_PACKAGING_TOOLCHAIN_TYPE")

def _archive_from_target(target):
    for file in target[DefaultInfo].files.to_list():
        if file.basename.endswith(".zip"):
            return file
    fail("No macOS archive (.zip) found in %s" % target.label)

def _macos_pkg_impl(ctx):
    archive = _archive_from_target(ctx.attr.application)
    out = ctx.actions.declare_file(ctx.label.name + ".pkg")

    args = ctx.actions.args()
    args.add("--archive", archive)
    args.add("--output", out)
    args.add("--identifier", ctx.attr.identifier)
    args.add("--version", ctx.attr.version)
    args.add("--install-location", ctx.attr.install_location)

    inputs = [archive]
    execution_requirements = {}
    if ctx.attr.signing:
        signing = ctx.attr.signing[SigningInfo]
        if not signing.identity:
            fail("macos_pkg '%s': signing identity is required" % ctx.label.name)
        args.add("--sign-identity", signing.identity)
        args.add("--certificate", signing.certificate)
        args.add("--password-env", signing.password_env)
        inputs.append(signing.certificate)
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
        AppPackageInfo(
            artifact = out,
            metadata = {
                "artifact_kind": "pkg",
                "identity": ctx.attr.identifier,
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
        ),
        "identifier": attr.string(
            doc = "Installer package identifier, e.g. com.example.app.",
            mandatory = True,
        ),
        "install_location": attr.string(
            default = "/Applications",
            doc = "Installation directory.",
        ),
        "signing": attr.label(
            doc = "Optional installer signing credentials (Developer ID Installer).",
            providers = [SigningInfo],
        ),
        "version": attr.string(
            doc = "Installer package version.",
            mandatory = True,
        ),
    },
    doc = "Builds a macOS installer package (.pkg) from a macos_application.",
    toolchains = [MACOS_PACKAGING_TOOLCHAIN_TYPE],
)

def _macos_dmg_impl(ctx):
    archive = _archive_from_target(ctx.attr.application)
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
        AppPackageInfo(
            artifact = out,
            metadata = {"artifact_kind": "dmg"},
            platform = "macos",
        ),
    ]

macos_dmg = rule(
    implementation = _macos_dmg_impl,
    attrs = {
        "application": attr.label(
            doc = "macos_application target.",
            mandatory = True,
        ),
        "volume_name": attr.string(
            default = "Install",
            doc = "Disk image volume name.",
        ),
    },
    doc = "Builds a macOS disk image (.dmg) from a macos_application.",
    toolchains = [MACOS_PACKAGING_TOOLCHAIN_TYPE],
)
