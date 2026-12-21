"""Implementation of python."""

load("@bazel_lib//lib:copy_file.bzl", "COPY_FILE_TOOLCHAINS", "copy_file_action")
load("@rules_python//python:defs.bzl", "py_library")
load("//rust_xcross_toolkit/uniffi:providers.bzl", "UniffiInfo")

def _uniffi_python_module_impl(ctx):
    info = ctx.attr.library[UniffiInfo]

    # The generated loader opens the native library next to the Python module,
    # so all modules and the library are staged into the same directory.
    native_lib = info.shared_library.to_list()[0]
    py_outs = []
    for src in info.python_srcs.to_list():
        py_out = ctx.actions.declare_file(ctx.label.name + "/" + src.basename)
        copy_file_action(ctx, src, py_out)
        py_outs.append(py_out)

    native_out = ctx.actions.declare_file(ctx.label.name + "/" + native_lib.basename)
    copy_file_action(ctx, native_lib, native_out)

    return [
        DefaultInfo(files = depset(py_outs + [native_out])),
        OutputGroupInfo(
            native = depset([native_out]),
            python = depset(py_outs),
        ),
    ]

_uniffi_python_module = rule(
    implementation = _uniffi_python_module_impl,
    attrs = {
        "library": attr.label(
            doc = "UniFFI library that generated Python bindings.",
            mandatory = True,
            providers = [UniffiInfo],
        ),
    },
    doc = "Stages a Python module and its native library in one directory.",
    toolchains = COPY_FILE_TOOLCHAINS,
)

def uniffi_python_library(name, library, deps = [], **kwargs):
    """Builds a `py_library` for the Python bindings generated from `library`.

    The generated Python module loads the shared library from its own
    directory, so both are copied together and the directory is added to the
    import path.

    `library` must have been generated with a shared library, i.e. its
    `languages` must include `python`.

    Args:
        name: Name of the resulting `py_library`.
        library: An `uniffi_library` target that generated Python bindings.
        deps: Additional Python dependencies.
        **kwargs: Forwarded to `py_library`.
    """
    module = name + "_module"
    _uniffi_python_module(name = module, library = library)
    native.filegroup(name = name + "_py", srcs = [module], output_group = "python")
    native.filegroup(name = name + "_native", srcs = [module], output_group = "native")

    py_library(
        name = name,
        srcs = [name + "_py"],
        data = [name + "_native"],
        imports = [native.package_name() + "/" + module],
        deps = deps,
        **kwargs
    )

visibility([
    "//docs:__pkg__",
    "//rust_xcross_toolkit/uniffi:__pkg__",
])
