"""Apple packaging adapters.

`rules_apple` already builds, signs and archives the `.ipa`; these rules only
normalize the outputs into `AppPackageInfo`.
"""

load("@rules_apple//apple:providers.bzl", "AppleBundleInfo")
load("//rust_xcross_toolkit/deploy:providers.bzl", "AppMetadataInfo", "AppPackageInfo")

def _ios_package_impl(ctx):
    bundle = ctx.attr.application[AppleBundleInfo]
    ipa = bundle.archive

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
        AppMetadataInfo(
            entitlements = bundle.entitlements,
            identity = bundle.bundle_id,
            manifest = None,
        ),
        AppPackageInfo(
            artifact = ipa,
            metadata = {
                "artifact_kind": "ipa",
                "identity": bundle.bundle_id,
                "minimum_os_version": bundle.minimum_os_version,
                "platform_type": bundle.platform_type,
            },
            platform = "ios",
        ),
    ]

ios_package = rule(
    implementation = _ios_package_impl,
    attrs = {
        "application": attr.label(
            doc = "ios_application target.",
            mandatory = True,
            providers = [AppleBundleInfo],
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
