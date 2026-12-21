"""Implementation of swift."""

load("@bazel_lib//lib:copy_file.bzl", "COPY_FILE_TOOLCHAINS", "copy_file_action")
load("@rules_cc//cc:defs.bzl", "cc_import")
load("@rules_swift//swift:swift.bzl", "swift_interop_hint", "swift_library")
load("//rust_xcross_toolkit/uniffi:providers.bzl", "UniffiInfo")
load("//rust_xcross_toolkit/uniffi/private:extract.bzl", "uniffi_files")

def _ffi_module_impl(ctx):
    info = ctx.attr.library[UniffiInfo]

    # Co-locate every FFI header with the umbrella modulemap so the `header`
    # directives resolve relative to the modulemap.
    directory = ctx.label.name + "/headers"
    headers = []
    for header in info.ffi_header.to_list():
        out = ctx.actions.declare_file(directory + "/" + header.basename)
        copy_file_action(ctx, header, out)
        headers.append(out)

    lines = []
    for module in ctx.attr.modules or info.crate_names:
        lines.append("module {0}FFI {{\n    header \"{0}FFI.h\"\n    export *\n}}".format(module))
    modulemap = ctx.actions.declare_file(directory + "/umbrella.modulemap")
    ctx.actions.write(modulemap, "\n".join(lines) + "\n")

    return [
        DefaultInfo(files = depset(headers + [modulemap])),
        OutputGroupInfo(
            headers = depset(headers),
            modulemap = depset([modulemap]),
        ),
    ]

_uniffi_swift_ffi_module = rule(
    implementation = _ffi_module_impl,
    attrs = {
        "library": attr.label(
            doc = "UniFFI library that generated the Swift FFI headers.",
            mandatory = True,
            providers = [UniffiInfo],
        ),
        "modules": attr.string_list(
            doc = "Crate/module names to expose; defaults to the library's crate names.",
        ),
    },
    doc = "Stages FFI headers and an umbrella modulemap in one directory.",
    toolchains = COPY_FILE_TOOLCHAINS,
)

def uniffi_swift_library(name, library, deps = [], module_name = None, modules = [], **kwargs):
    """Builds a `swift_library` for the Swift bindings generated from `library`.

    UniFFI generates one Swift source and one C FFI module per crate in the
    library. All Swift sources are compiled into a single Swift module, and the
    FFI headers are exposed through one umbrella modulemap.

    Args:
        name: Name of the resulting `swift_library`.
        library: An `uniffi_library` target that generated Swift bindings.
        deps: Additional Swift dependencies.
        module_name: Swift module name; defaults to `name`.
        modules: Crate/module names to expose; defaults to the crate names
            collected by `uniffi_library`.
        **kwargs: Forwarded to `swift_library`.
    """
    module_name = module_name or name

    uniffi_files(name = name + "_swift_srcs", library = library, kind = "swift_srcs")
    uniffi_files(name = name + "_static", library = library, kind = "static_library")

    _uniffi_swift_ffi_module(name = name + "_ffi_module", library = library, modules = modules)
    native.filegroup(name = name + "_headers", srcs = [name + "_ffi_module"], output_group = "headers")
    native.filegroup(name = name + "_modulemap", srcs = [name + "_ffi_module"], output_group = "modulemap")

    swift_interop_hint(
        name = name + "_interop",
        module_map = name + "_modulemap",
        module_name = (modules[0] if modules else module_name) + "FFI",
    )

    cc_import(
        name = name + "_ffi",
        alwayslink = True,
        aspect_hints = [name + "_interop"],
        hdrs = [name + "_headers"],
        static_library = name + "_static",
    )

    swift_library(
        name = name,
        srcs = [name + "_swift_srcs"],
        module_name = module_name,
        deps = [name + "_ffi"] + deps,
        **kwargs
    )

visibility([
    "//docs:__pkg__",
    "//rust_xcross_toolkit/uniffi:__pkg__",
])
