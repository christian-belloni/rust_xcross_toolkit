"""The Android packaging toolchain."""

ANDROID_PACKAGING_TOOLCHAIN_TYPE = Label("//rust_xcross_toolkit/deploy/android:android_packaging_toolchain_type")

def _android_packaging_toolchain_impl(ctx):
    return [platform_common.ToolchainInfo(
        aab_sign = ctx.attr.aab_sign[DefaultInfo].files_to_run,
        apksigner = ctx.attr.apksigner[DefaultInfo].files_to_run,
        zipalign = ctx.attr.zipalign[DefaultInfo].files_to_run,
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
            default = Label("@androidsdk//:apksigner"),
            doc = "Android APK signer from the SDK.",
            executable = True,
        ),
        "zipalign": attr.label(
            cfg = "exec",
            default = Label("@androidsdk//:zipalign"),
            doc = "Android zip aligner from the SDK.",
            executable = True,
        ),
    },
    doc = "Provides the Android packaging executables.",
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
