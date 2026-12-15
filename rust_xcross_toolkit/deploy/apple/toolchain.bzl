"""The macOS packaging toolchain."""

MACOS_PACKAGING_TOOLCHAIN_TYPE = Label("//rust_xcross_toolkit/deploy/apple:macos_packaging_toolchain_type")

def _macos_packaging_toolchain_impl(ctx):
    return [platform_common.ToolchainInfo(
        dmg_pack = ctx.attr.dmg_pack[DefaultInfo].files_to_run,
        notarize = ctx.attr.notarize[DefaultInfo].files_to_run,
        pkg_pack = ctx.attr.pkg_pack[DefaultInfo].files_to_run,
    )]

macos_packaging_toolchain = rule(
    implementation = _macos_packaging_toolchain_impl,
    attrs = {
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
            default = Label("//tools/notarytool:notarize"),
            doc = "Tool that notarizes and staples .pkg/.dmg files.",
            executable = True,
        ),
    },
    doc = "Provides the macOS packaging executables.",
)

def declare_macos_packaging_toolchain(name, **kwargs):
    """Declares a `macos_packaging_toolchain` and its `toolchain()` target.

    The toolchain is restricted to macOS execution because it relies on
    pkgbuild/productbuild/hdiutil.

    Args:
        name: Name of the resulting `toolchain` target.
        **kwargs: Forwarded to `macos_packaging_toolchain`.
    """
    impl_name = name + "_impl"
    macos_packaging_toolchain(name = impl_name, **kwargs)
    native.toolchain(
        name = name,
        toolchain = ":" + impl_name,
        toolchain_type = MACOS_PACKAGING_TOOLCHAIN_TYPE,
        exec_compatible_with = ["@platforms//os:macos"],
    )
