"""The packaging toolchains: MSIX, Android and macOS."""

MSIX_TOOLCHAIN_TYPE = Label("//toolchains:msix_toolchain_type")

def _msix_toolchain_impl(ctx):
    return [platform_common.ToolchainInfo(
        bundle_pack = ctx.attr.bundle_pack[DefaultInfo].files_to_run,
        pack = ctx.attr.pack[DefaultInfo].files_to_run,
        sign = ctx.attr.sign[DefaultInfo].files_to_run,
    )]

msix_toolchain = rule(
    implementation = _msix_toolchain_impl,
    attrs = {
        "bundle_pack": attr.label(
            cfg = "exec",
            default = Label("//tools/msix_bundle_pack:msix_bundle_pack"),
            doc = "Tool that assembles .msixbundle archives.",
            executable = True,
        ),
        "pack": attr.label(
            cfg = "exec",
            default = Label("//tools/msix_pack:msix_pack"),
            doc = "Tool that assembles .msix archives.",
            executable = True,
        ),
        "sign": attr.label(
            cfg = "exec",
            default = Label("//tools/msix_sign:msix_sign"),
            doc = "Tool that signs .msix archives.",
            executable = True,
        ),
    },
    doc = "Provides the MSIX packaging executables.",
)

def declare_msix_toolchain(name, exec_compatible_with = [], **kwargs):
    """Declares a `msix_toolchain` together with its `toolchain()` target.

    Args:
        name: Name of the resulting `toolchain` target.
        exec_compatible_with: Constraints on the execution platform; pass
            `["@platforms//os:windows"]` for the signtool-backed signer.
        **kwargs: Forwarded to `msix_toolchain`, e.g. `pack` or `bundle_pack`.
    """
    impl_name = name + "_impl"
    msix_toolchain(name = impl_name, **kwargs)
    native.toolchain(
        name = name,
        exec_compatible_with = exec_compatible_with,
        toolchain = ":" + impl_name,
        toolchain_type = MSIX_TOOLCHAIN_TYPE,
    )

ANDROID_PACKAGING_TOOLCHAIN_TYPE = Label("//toolchains:android_packaging_toolchain_type")

# The SDK toolchain registered from the root module (@androidsdk).
_ANDROID_SDK_TOOLCHAIN_TYPE = Label("@rules_android//toolchains/android_sdk:toolchain_type")

def _files_to_run(target):
    return target[DefaultInfo].files_to_run if target else None

def _android_packaging_toolchain_impl(ctx):
    sdk = ctx.toolchains[_ANDROID_SDK_TOOLCHAIN_TYPE].android_sdk_info
    return [platform_common.ToolchainInfo(
        aab_sign = ctx.attr.aab_sign[DefaultInfo].files_to_run,
        apksigner = _files_to_run(ctx.attr.apksigner) or sdk.apk_signer,
        zipalign = _files_to_run(ctx.attr.zipalign) or sdk.zip_align,
    )]

android_packaging_toolchain = rule(
    implementation = _android_packaging_toolchain_impl,
    attrs = {
        "aab_sign": attr.label(
            cfg = "exec",
            default = Label("//tools/android_sign:aab_sign"),
            doc = "Jar signer for AAB files.",
            executable = True,
        ),
        "apksigner": attr.label(
            cfg = "exec",
            doc = "Optional apksigner override; defaults to the Android SDK toolchain's.",
            executable = True,
        ),
        "zipalign": attr.label(
            cfg = "exec",
            doc = "Optional zipalign override; defaults to the Android SDK toolchain's.",
            executable = True,
        ),
    },
    doc = "Provides the Android packaging executables (SDK tools from @androidsdk).",
    toolchains = [_ANDROID_SDK_TOOLCHAIN_TYPE],
)

def declare_android_packaging_toolchain(name, **kwargs):
    """Declares an `android_packaging_toolchain` and its `toolchain()` target.

    Args:
        name: Name of the resulting `toolchain` target.
        **kwargs: Forwarded to `android_packaging_toolchain`.
    """
    impl_name = name + "_impl"
    android_packaging_toolchain(name = impl_name, **kwargs)
    native.toolchain(
        name = name,
        toolchain = ":" + impl_name,
        toolchain_type = ANDROID_PACKAGING_TOOLCHAIN_TYPE,
    )

MACOS_PACKAGING_TOOLCHAIN_TYPE = Label("//toolchains:macos_packaging_toolchain_type")

def _executable(target):
    """Returns the executable file of a tool target (rule or filegroup)."""
    if not target:
        return None
    default_info = target[DefaultInfo]
    executable = default_info.files_to_run.executable if default_info.files_to_run else None
    if executable:
        return executable
    files = default_info.files.to_list()
    if len(files) != 1:
        fail("expected exactly one file, got %d" % len(files))
    return files[0]

def _macos_packaging_toolchain_impl(ctx):
    return [platform_common.ToolchainInfo(
        codesign = ctx.attr.codesign[DefaultInfo].files_to_run,
        dmg_pack = ctx.attr.dmg_pack[DefaultInfo].files_to_run,
        notarize = ctx.attr.notarize[DefaultInfo].files_to_run,
        pkg_pack = ctx.attr.pkg_pack[DefaultInfo].files_to_run,
        staple = _executable(ctx.attr.staple),
    )]

macos_packaging_toolchain = rule(
    implementation = _macos_packaging_toolchain_impl,
    attrs = {
        "codesign": attr.label(
            cfg = "exec",
            default = Label("//tools/codesign:portable"),
            doc = "Signing wrapper that normalizes Apple's codesign and rcodesign.",
            executable = True,
        ),
        "dmg_pack": attr.label(
            cfg = "exec",
            default = Label("//tools/macos_dmg:macos_dmg"),
            doc = "Tool that builds .dmg disk images.",
            executable = True,
        ),
        "pkg_pack": attr.label(
            cfg = "exec",
            default = Label("//tools/macos_pkg:macos_pkg"),
            doc = "Tool that builds .pkg installers.",
            executable = True,
        ),
        "notarize": attr.label(
            cfg = "exec",
            default = Label("//tools/notarytool:native"),
            doc = "Tool that notarizes and staples .pkg/.dmg files.",
            executable = True,
        ),
        "staple": attr.label(
            cfg = "exec",
            doc = "Optional tool that staples notarization tickets (e.g. rcodesign).",
            executable = True,
        ),
    },
    doc = "Provides the macOS packaging executables.",
)

def declare_macos_packaging_toolchain(name, exec_compatible_with = [], tags = [], **kwargs):
    """Declares a `macos_packaging_toolchain` and its `toolchain()` target.

    Args:
        name: Name of the resulting `toolchain` target.
        exec_compatible_with: Constraints on the execution platform; pass
            `["@platforms//os:macos"]` for the native toolchain, or nothing
            for a portable one.
        tags: Tags for the `toolchain()` target, e.g. `["manual"]` to keep
            wildcard builds from fetching its prebuilt binaries.
        **kwargs: Forwarded to `macos_packaging_toolchain`.
    """
    impl_name = name + "_impl"
    macos_packaging_toolchain(name = impl_name, tags = tags, **kwargs)
    native.toolchain(
        name = name,
        exec_compatible_with = exec_compatible_with,
        tags = tags,
        toolchain = ":" + impl_name,
        toolchain_type = MACOS_PACKAGING_TOOLCHAIN_TYPE,
    )
