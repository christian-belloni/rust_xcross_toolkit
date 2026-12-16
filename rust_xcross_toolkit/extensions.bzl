"""Module extension for the prebuilt uniffi-bindgen toolchain.

Usage in the root MODULE.bazel:

```starlark
uniffi = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit:extensions.bzl", "uniffi")
uniffi.toolchain(version = "0.2.0")
use_repo(uniffi, "uniffi_bindgen_toolchain")

register_toolchains("@uniffi_bindgen_toolchain//:default")
```

This downloads a prebuilt binary for the host platform instead of compiling the
CLI from source, so no Rust toolchain is needed. Use the source toolchain
`@rust_xcross_toolkit//toolchains:default_uniffi` when a prebuilt binary is not
available for your platform.
"""

load("//rust_xcross_toolkit/private:binary_repository.bzl", "uniffi_bindgen_binary_repository")
load("//rust_xcross_toolkit/private:certificate_repository.bzl", "certificate_repository")

_toolchain_tag = tag_class(
    attrs = {
        "name": attr.string(
            doc = "Repository name to generate.",
            default = "uniffi_bindgen_toolchain",
        ),
        "sha256s": attr.string_dict(
            doc = "Optional SHA-256 of the archive, keyed by host triple.",
        ),
        "triple": attr.string(
            doc = "Override the detected host triple (for testing).",
        ),
        "url_template": attr.string(
            doc = "URL template with {version} and {triple} placeholders.",
        ),
        "urls": attr.string_dict(
            doc = "Optional archive URL, keyed by host triple.",
        ),
        "version": attr.string(
            doc = "Toolkit release version, e.g. 0.2.0.",
        ),
    },
    doc = "Downloads a prebuilt uniffi-bindgen toolchain for the host.",
)

def _uniffi_extension_impl(mctx):
    for module in mctx.modules:
        for tag in module.tags.toolchain:
            uniffi_bindgen_binary_repository(
                name = tag.name,
                sha256s = tag.sha256s,
                triple = tag.triple,
                url_template = tag.url_template,
                urls = tag.urls,
                version = tag.version,
            )

uniffi = module_extension(
    implementation = _uniffi_extension_impl,
    tag_classes = {"toolchain": _toolchain_tag},
    doc = "Provides a prebuilt uniffi-bindgen toolchain for the host platform.",
)

_certificate_tag = tag_class(
    attrs = {
        "filename": attr.string(
            default = "certificate.pfx",
            doc = "Certificate file name in the generated repository.",
        ),
        "name": attr.string(
            default = "signing_certificate",
            doc = "Repository name to generate.",
        ),
    },
    doc = "Exposes a signing certificate from $SIGNING_CERTIFICATE_PATH.",
)

def _signing_extension_impl(mctx):
    for module in mctx.modules:
        for tag in module.tags.certificate:
            certificate_repository(name = tag.name, filename = tag.filename)

signing = module_extension(
    implementation = _signing_extension_impl,
    tag_classes = {"certificate": _certificate_tag},
    doc = "Provides a signing certificate from the environment without committing it.",
)
