"""Swift adapters for UniFFI generated bindings."""

load("@rules_cc//cc:defs.bzl", "cc_import")
load("@rules_swift//swift:swift.bzl", "swift_interop_hint", "swift_library")
load("//rust_xcross_toolkit:providers.bzl", "UniffiInfo")

def _uniffi_field_impl(ctx):
    info = ctx.attr.library[UniffiInfo]
    return [DefaultInfo(files = getattr(info, ctx.attr.field))]

_uniffi_field = rule(
    implementation = _uniffi_field_impl,
    attrs = {
        "field": attr.string(
            doc = "UniffiInfo field to expose.",
            mandatory = True,
        ),
        "library": attr.label(
            doc = "UniFFI library to extract from.",
            mandatory = True,
            providers = [UniffiInfo],
        ),
    },
    doc = "Exposes one UniffiInfo field as DefaultInfo files.",
)

def _macos_deployment_copts(version):
    """Deployment-target copts for macOS targets.

    The hermetic LLVM C++ toolchain reports an unversioned triple, so Swift
    needs an explicit `-target` with a version. Non-macOS targets are
    unaffected.
    """
    return select({
        Label("//rust_xcross_toolkit:macos_aarch64"): ["-target", "arm64-apple-macos" + version],
        Label("//rust_xcross_toolkit:macos_x86_64"): ["-target", "x86_64-apple-macos" + version],
        "//conditions:default": [],
    })

def uniffi_swift_library(name, library, module_name, deps = [], minimum_os_version = "12.0", **kwargs):
    """Builds a `swift_library` for the Swift bindings generated from `library`.

    The generated C FFI module (header + modulemap + static library) is wired in
    as well, so the resulting target is ready to use from an application.

    Args:
        name: Name of the resulting `swift_library`.
        library: An `uniffi_library` target that generated Swift bindings.
        module_name: Swift module name; must match the UniFFI module name.
        deps: Additional Swift dependencies.
        minimum_os_version: macOS deployment target. Set to "" to omit it.
        **kwargs: Forwarded to `swift_library`.
    """
    copts = kwargs.pop("copts", [])
    if minimum_os_version:
        copts = _macos_deployment_copts(minimum_os_version) + copts

    _uniffi_field(name = name + "_swift_srcs", library = library, field = "swift_srcs")
    _uniffi_field(name = name + "_header", library = library, field = "ffi_header")
    _uniffi_field(name = name + "_modulemap", library = library, field = "ffi_modulemap")
    _uniffi_field(name = name + "_static", library = library, field = "static_library")

    swift_interop_hint(
        name = name + "_interop",
        module_map = name + "_modulemap",
        module_name = module_name + "FFI",
    )

    cc_import(
        name = name + "_ffi",
        alwayslink = True,
        aspect_hints = [name + "_interop"],
        hdrs = [name + "_header"],
        static_library = name + "_static",
    )

    swift_library(
        name = name,
        srcs = [name + "_swift_srcs"],
        copts = copts,
        module_name = module_name,
        deps = [name + "_ffi"] + deps,
        **kwargs
    )
