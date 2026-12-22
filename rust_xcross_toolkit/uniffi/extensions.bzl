"""Module extension for the prebuilt uniffi-bindgen toolchain.

Usage in the root MODULE.bazel:

```starlark
uniffi = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit/uniffi:extensions.bzl", "uniffi")
uniffi.toolchain(version = "0.2.0")
use_repo(uniffi, "uniffi_bindgen_toolchain")

register_toolchains("@uniffi_bindgen_toolchain//:default")
```

This downloads a prebuilt binary for the host platform instead of compiling the
CLI from source, so no Rust toolchain is needed. Register
`@rust_xcross_toolkit//toolchains:source_built_uniffi_toolchain` when a prebuilt
binary is not available for your platform.
"""

load("//rust_xcross_toolkit/uniffi/private:binary_repository.bzl", "uniffi_bindgen_binary_repository")

# Platforms with a published uniffi-bindgen archive. Each gets its own
# toolchain, constrained to that platform, so remote execution never runs a
# binary built for another OS or CPU.
_SUPPORTED_TRIPLES = [
    "aarch64-apple-darwin",
    "aarch64-unknown-linux-gnu",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-gnullvm",
    "x86_64-unknown-linux-gnu",
]

def _platform_repo_name(name, triple):
    return name + "_" + triple.replace("-", "_").replace(".", "_")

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
            doc = "Toolkit release version; defaults to the declaring module's version.",
        ),
    },
    doc = "Downloads a prebuilt uniffi-bindgen toolchain for the host.",
)

def _uniffi_extension_impl(mctx):
    for module in mctx.modules:
        for tag in module.tags.toolchain:
            version = tag.version or module.version

            # The host toolchain is kept for compatibility; the repository
            # rule constrains it to the platform of the binary it downloads.
            uniffi_bindgen_binary_repository(
                name = tag.name,
                sha256s = tag.sha256s,
                triple = tag.triple,
                url_template = tag.url_template,
                urls = tag.urls,
                version = version,
            )
            if tag.triple:
                continue
            for triple in _SUPPORTED_TRIPLES:
                uniffi_bindgen_binary_repository(
                    name = _platform_repo_name(tag.name, triple),
                    sha256s = tag.sha256s,
                    triple = triple,
                    url_template = tag.url_template,
                    urls = tag.urls,
                    version = version,
                )

uniffi = module_extension(
    implementation = _uniffi_extension_impl,
    tag_classes = {"toolchain": _toolchain_tag},
    doc = "Provides a prebuilt uniffi-bindgen toolchain for the host platform.",
)
