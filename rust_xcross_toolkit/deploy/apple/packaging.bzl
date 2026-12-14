"""Apple packaging adapters.

`rules_apple` already builds, signs and archives the `.ipa`; these rules only
normalize the outputs into `AppPackageInfo`.
"""

load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo")

def _ios_package_impl(ctx):
    ipa = None
    for file in ctx.attr.application[DefaultInfo].files.to_list():
        if file.basename.endswith(".ipa"):
            ipa = file
            break
    if not ipa:
        fail("No .ipa found in %s" % ctx.attr.application.label)

    groups = {"ipa": depset([ipa])}
    outputs = [ipa]
    if ctx.attr.verify:
        stamp = ctx.actions.declare_file(ctx.label.name + "/verified.stamp")
        args = ctx.actions.args()
        args.add("--ipa", ipa)
        args.add("--stamp", stamp)
        ctx.actions.run(
            inputs = [ipa],
            executable = ctx.attr._ipa_verify[DefaultInfo].files_to_run,
            arguments = [args],
            outputs = [stamp],
            mnemonic = "IpaVerify",
            progress_message = "Verifying IPA for %{label}",
        )
        groups["verified"] = depset([stamp])
        outputs.append(stamp)
    if ctx.attr.dsyms:
        dsyms = getattr(ctx.attr.application[OutputGroupInfo], "dsyms", None)
        if dsyms == None:
            fail("%s does not produce a dsyms output group" % ctx.attr.application.label)
        groups["dsyms"] = dsyms

    return [
        DefaultInfo(files = depset(outputs)),
        OutputGroupInfo(**groups),
        AppPackageInfo(
            artifact = ipa,
            metadata = {"artifact_kind": "ipa"},
            platform = "ios",
        ),
    ]

ios_package = rule(
    implementation = _ios_package_impl,
    attrs = {
        "application": attr.label(
            doc = "ios_application target.",
            mandatory = True,
        ),
        "dsyms": attr.bool(
            default = False,
            doc = "Expose the dSYM archive in the dsyms output group.",
        ),
        "verify": attr.bool(
            default = True,
            doc = "Verify the IPA structure as part of the build.",
        ),
        "_ipa_verify": attr.label(
            cfg = "exec",
            default = Label("//tools/ipa_verify:ipa_verify"),
            executable = True,
        ),
    },
    doc = "Exposes the signed IPA from ios_application as AppPackageInfo.",
)
