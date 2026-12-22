"""The store upload toolchain."""

STORE_UPLOAD_TOOLCHAIN_TYPE = Label("//toolchains:store_upload_toolchain_type")

def _store_upload_toolchain_impl(ctx):
    default_info = ctx.attr.upload[DefaultInfo]

    # Works for both an executable rule (rust_binary) and a plain filegroup
    # (a downloaded prebuilt binary).
    executable = default_info.files_to_run.executable if default_info.files_to_run else None
    if not executable:
        files = default_info.files.to_list()
        if len(files) != 1:
            fail("upload must produce exactly one file, got %d" % len(files))
        executable = files[0]

    return [platform_common.ToolchainInfo(
        upload = default_info.files_to_run,
        upload_file = executable,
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

def declare_store_upload_toolchain(name, exec_compatible_with = [], tags = [], **kwargs):
    """Declares a `store_upload_toolchain` and its `toolchain()` target.

    Args:
        name: Name of the resulting `toolchain` target.
        exec_compatible_with: Constraints on the execution platform.
        tags: Tags for the `toolchain()` target and its implementation, e.g.
            `["manual"]` to keep wildcard builds from fetching prebuilt
            binaries.
        **kwargs: Forwarded to `store_upload_toolchain`.
    """
    impl_name = name + "_impl"
    store_upload_toolchain(name = impl_name, tags = tags, **kwargs)
    native.toolchain(
        name = name,
        exec_compatible_with = exec_compatible_with,
        tags = tags,
        toolchain = ":" + impl_name,
        toolchain_type = STORE_UPLOAD_TOOLCHAIN_TYPE,
    )
