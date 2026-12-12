"""MSIX bundle packaging.

A bundle (.msixbundle) groups architecture-specific MSIX packages into one
distribution artifact. Unsigned, like the individual packages.
"""

load("//deploy:providers.bzl", "AppPackageInfo")

def _msixbundle_impl(ctx):
    packages = [dep[AppPackageInfo] for dep in ctx.attr.packages]
    if not packages:
        fail("msixbundle '%s' needs at least one package" % ctx.label.name)

    first = packages[0].metadata
    for package in packages[1:]:
        for field in ["identity", "publisher", "version"]:
            if package.metadata[field] != first[field]:
                fail("msixbundle '%s': packages must share %s (%s != %s)" % (
                    ctx.label.name,
                    field,
                    package.metadata[field],
                    first[field],
                ))

    out = ctx.actions.declare_file(ctx.label.name + ".msixbundle")

    args = ctx.actions.args()
    args.add("--out", out)
    args.add("--identity", first["identity"])
    args.add("--publisher", first["publisher"])
    args.add("--version", first["version"])
    for package in packages:
        args.add("--package", "%s|%s|%s" % (
            package.artifact.path,
            package.metadata["architecture"],
            package.metadata["version"],
        ))

    ctx.actions.run(
        inputs = depset([package.artifact for package in packages]),
        executable = ctx.attr._tool[DefaultInfo].files_to_run,
        arguments = [args],
        outputs = [out],
        mnemonic = "MsixBundlePack",
        progress_message = "Packaging MSIX bundle for %{label}",
    )

    return [
        DefaultInfo(files = depset([out])),
        AppPackageInfo(
            artifact = out,
            metadata = {
                "architecture": "neutral",
                "identity": first["identity"],
                "publisher": first["publisher"],
                "version": first["version"],
            },
            platform = "windows",
        ),
    ]

msixbundle = rule(
    implementation = _msixbundle_impl,
    attrs = {
        "packages": attr.label_list(
            doc = "MSIX packages (same identity, publisher and version).",
            mandatory = True,
            providers = [AppPackageInfo],
        ),
        "_tool": attr.label(
            cfg = "exec",
            default = Label("//tools/msix_bundle_pack:msix_bundle_pack"),
            executable = True,
        ),
    },
    doc = "Groups architecture-specific MSIX packages into an unsigned MSIX bundle.",
)
