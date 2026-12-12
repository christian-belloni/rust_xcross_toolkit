"""The UniFFI toolchain.

Rules read the `uniffi-bindgen` CLI through
`ctx.toolchains[UNIFFI_TOOLCHAIN_TYPE].uniffi_bindgen`. Toolchains only take
effect when registered by the root module; see `docs/toolchains.md`.
"""

UNIFFI_TOOLCHAIN_TYPE = Label("//toolchains:uniffi_toolchain_type")

def _uniffi_toolchain_impl(ctx):
    return [platform_common.ToolchainInfo(
        # The uniffi-bindgen executable, configured for the exec platform.
        uniffi_bindgen = ctx.executable.uniffi_bindgen,
    )]

uniffi_toolchain = rule(
    implementation = _uniffi_toolchain_impl,
    attrs = {
        "uniffi_bindgen": attr.label(
            doc = """The uniffi-bindgen CLI executable.

It runs during the build, so it must be built for the exec platform, and it
must expose the `generate` subcommand (typically via
`uniffi::uniffi_bindgen_main()`).
""",
            executable = True,
            cfg = "exec",
            mandatory = True,
        ),
    },
    doc = "Provides the uniffi-bindgen CLI to the UniFFI rules.",
)

def declare_uniffi_toolchain(name, uniffi_bindgen, **kwargs):
    """Declares a `uniffi_toolchain` together with its `toolchain()` target.

    Args:
        name: Name of the resulting `toolchain` target.
        uniffi_bindgen: Label of the uniffi-bindgen executable.
        **kwargs: Forwarded to the underlying `toolchain` rule, e.g.
            `exec_compatible_with` or `target_settings`.
    """
    impl_name = name + "_impl"
    uniffi_toolchain(name = impl_name, uniffi_bindgen = uniffi_bindgen)
    native.toolchain(
        name = name,
        toolchain = ":" + impl_name,
        toolchain_type = UNIFFI_TOOLCHAIN_TYPE,
        **kwargs
    )
