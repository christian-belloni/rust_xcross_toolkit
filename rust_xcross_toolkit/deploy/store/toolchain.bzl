"""The store upload toolchain."""

STORE_UPLOAD_TOOLCHAIN_TYPE = Label("//rust_xcross_toolkit/deploy/store:store_upload_toolchain_type")

def _store_upload_toolchain_impl(ctx):
    return [platform_common.ToolchainInfo(
        upload = ctx.attr.upload[DefaultInfo].files_to_run,
    )]

store_upload_toolchain = rule(
    implementation = _store_upload_toolchain_impl,
    attrs = {
        "upload": attr.label(
            cfg = "exec",
            default = Label("//tools/store_upload:store_upload"),
            doc = "Store upload tool (all platforms).",
            executable = True,
        ),
    },
    doc = "Provides the store upload executable.",
)

def declare_store_upload_toolchain(name, **kwargs):
    """Declares a `store_upload_toolchain` and its `toolchain()` target.

    Args:
        name: Name of the resulting `toolchain` target.
        **kwargs: Forwarded to `store_upload_toolchain`.
    """
    impl_name = name + "_impl"
    store_upload_toolchain(name = impl_name, **kwargs)
    native.toolchain(
        name = name,
        toolchain = ":" + impl_name,
        toolchain_type = STORE_UPLOAD_TOOLCHAIN_TYPE,
    )
