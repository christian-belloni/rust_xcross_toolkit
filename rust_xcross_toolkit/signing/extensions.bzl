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
