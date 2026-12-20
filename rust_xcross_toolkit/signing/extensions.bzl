"""Module extension for injecting signing certificates.

Usage in the root MODULE.bazel:

```starlark
signing = use_extension("@rust_xcross_toolkit//rust_xcross_toolkit/signing:extensions.bzl", "signing")
signing.certificate(name = "signing_certificate")
use_repo(signing, "signing_certificate")
```

The certificate file is read from `$SIGNING_CERTIFICATE_PATH` (or the legacy
`$MSIX_CERTIFICATE_PATH`) at repository time, so no secret is committed.
"""

load("//rust_xcross_toolkit/signing/private:certificate_repository.bzl", "certificate_repository")
load("//rust_xcross_toolkit/signing/private:rcodesign_repository.bzl", "rcodesign_binary_repository")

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

_rcodesign_tag = tag_class(
    attrs = {
        "name": attr.string(
            doc = "Repository name to generate.",
            default = "rcodesign",
        ),
        "sha256s": attr.string_dict(
            doc = "Optional SHA-256 of the archive, keyed by host triple.",
        ),
        "triple": attr.string(
            doc = "Override the detected host triple (for testing).",
        ),
        "url_template": attr.string(
            doc = "URL template with {version}, {triple} and {ext} placeholders.",
        ),
        "urls": attr.string_dict(
            doc = "Optional archive URL, keyed by host triple.",
        ),
        "version": attr.string(
            doc = "apple-codesign release version, e.g. 0.29.0.",
        ),
    },
    doc = "Downloads a prebuilt rcodesign for the host.",
)

def _rcodesign_extension_impl(mctx):
    for module in mctx.modules:
        for tag in module.tags.toolchain:
            rcodesign_binary_repository(
                name = tag.name,
                sha256s = tag.sha256s,
                triple = tag.triple,
                url_template = tag.url_template,
                urls = tag.urls,
                version = tag.version,
            )

rcodesign = module_extension(
    implementation = _rcodesign_extension_impl,
    tag_classes = {"toolchain": _rcodesign_tag},
    doc = "Provides a prebuilt rcodesign for the host platform.",
)
