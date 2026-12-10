"""The UniFFI toolchain."""

UNIFFI_TOOLCHAIN_TYPE = Label("//toolchains:uniffi_toolchain_type")

def _uniffi_toolchain_impl(ctx):
    return [platform_common.ToolchainInfo(
        uniffi_bindgen = ctx.executable.uniffi_bindgen,
    )]

uniffi_toolchain = rule(
    implementation = _uniffi_toolchain_impl,
    attrs = {
        "uniffi_bindgen": attr.label(
            doc = "The uniffi-bindgen CLI executable.",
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
        **kwargs: Forwarded to the underlying `toolchain` rule.
    """
    impl_name = name + "_impl"
    uniffi_toolchain(name = impl_name, uniffi_bindgen = uniffi_bindgen)
    native.toolchain(
        name = name,
        toolchain = ":" + impl_name,
        toolchain_type = UNIFFI_TOOLCHAIN_TYPE,
        **kwargs
    )
