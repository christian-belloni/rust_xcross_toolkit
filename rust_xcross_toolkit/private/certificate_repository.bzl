"""Repository rule for injecting a signing certificate from the environment."""

_ENV = "MSIX_CERTIFICATE_PATH"

def _certificate_repository_impl(rctx):
    path = rctx.getenv(_ENV)
    if not path:
        fail("Set %s to the path of the signing certificate." % _ENV)

    rctx.symlink(path, rctx.attr.filename)
    rctx.file("BUILD.bazel", """
exports_files(
    ["{filename}"],
    visibility = ["//visibility:public"],
)
""".format(filename = rctx.attr.filename))

certificate_repository = repository_rule(
    implementation = _certificate_repository_impl,
    attrs = {
        "filename": attr.string(
            default = "certificate.pfx",
            doc = "Name of the certificate file in the generated repository.",
        ),
    },
    environ = [_ENV],
    doc = "Exposes the signing certificate from $" + _ENV + " without committing it.",
)
