"""Exposes UniffiInfo fields as file targets.

Macros cannot read providers, so language adapters use this rule to turn a
provider field into a label that native rules (``cc_import``, ``kt_jvm_library``,
...) can consume.
"""

load("//rust_xcross_toolkit:providers.bzl", "UniffiInfo")

def _uniffi_field_impl(ctx):
    info = ctx.attr.library[UniffiInfo]
    return [DefaultInfo(files = getattr(info, ctx.attr.field))]

uniffi_field = rule(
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
