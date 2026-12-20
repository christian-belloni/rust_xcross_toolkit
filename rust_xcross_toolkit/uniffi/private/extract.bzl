"""Exposes UniffiInfo fields as file targets.

Macros cannot read providers, so language adapters use this rule to turn a
provider field into labels that native rules (``cc_import``, ``kt_jvm_library``,
...) can consume.
"""

load("//rust_xcross_toolkit/uniffi:providers.bzl", "UniffiInfo")

visibility(["//docs:__pkg__", "//rust_xcross_toolkit/uniffi:__pkg__"])

_MODULE_FILE_SUFFIXES = {
    "ffi_header": "FFI.h",
    "ffi_modulemap": "FFI.modulemap",
    "kotlin_srcs": ".kt",
    "python_srcs": ".py",
    "ruby_srcs": ".rb",
    "swift_srcs": ".swift",
}

def _module_file_name(crate, kind):
    suffix = _MODULE_FILE_SUFFIXES.get(kind)
    if not suffix:
        fail("%s does not support per-crate filtering" % kind)
    return crate + suffix

def _uniffi_files_impl(ctx):
    info = ctx.attr.library[UniffiInfo]
    files = getattr(info, ctx.attr.kind)
    if ctx.attr.crate:
        wanted = _module_file_name(ctx.attr.crate, ctx.attr.kind)
        files = depset([f for f in files.to_list() if f.basename == wanted])
    return [DefaultInfo(files = files)]

uniffi_files = rule(
    implementation = _uniffi_files_impl,
    attrs = {
        "crate": attr.string(
            doc = "Crate name to filter to; all files are exposed when empty.",
        ),
        "kind": attr.string(
            doc = "UniffiInfo field to expose, e.g. swift_srcs or ffi_header.",
            mandatory = True,
        ),
        "library": attr.label(
            doc = "UniFFI library to extract from.",
            mandatory = True,
            providers = [UniffiInfo],
        ),
    },
    doc = "Exposes one UniffiInfo field, optionally filtered to one crate.",
)
