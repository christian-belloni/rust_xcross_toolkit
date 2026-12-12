"""The MSIX packaging toolchain."""

MSIX_TOOLCHAIN_TYPE = Label("//rust_xcross_toolkit/deploy/windows:msix_toolchain_type")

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

def declare_msix_toolchain(name, **kwargs):
    """Declares a `msix_toolchain` together with its `toolchain()` target.

    Args:
        name: Name of the resulting `toolchain` target.
        **kwargs: Forwarded to `msix_toolchain`, e.g. `pack` or `bundle_pack`.
    """
    impl_name = name + "_impl"
    msix_toolchain(name = impl_name, **kwargs)
    native.toolchain(
        name = name,
        toolchain = ":" + impl_name,
        toolchain_type = MSIX_TOOLCHAIN_TYPE,
    )
