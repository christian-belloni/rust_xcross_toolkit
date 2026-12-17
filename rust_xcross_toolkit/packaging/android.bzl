"""Android packaging adapters.

Wraps `android_binary` (APK) and `android_application` (AAB) outputs in
`AppPackageInfo`. Feature modules are not supported yet.
"""

load("@rules_android//providers:providers.bzl", "AndroidBundleInfo", "AndroidIdeInfo")
load("//rust_xcross_toolkit/packaging:providers.bzl", "AppMetadataInfo", "AppPackageInfo")

def _apk_from_target(target):
    for file in target[DefaultInfo].files.to_list():
        if file.basename.endswith(".apk"):
            return file
    fail("No .apk found in %s" % target.label)

def _android_package_impl(ctx):
    apk = _apk_from_target(ctx.attr.apk)
    ide_info = ctx.attr.apk[AndroidIdeInfo]

    return [
        DefaultInfo(files = depset([apk])),
        AppMetadataInfo(
            entitlements = None,
            identity = "",
            manifest = ide_info.generated_manifest,
        ),
        AppPackageInfo(
            artifact = apk,
            metadata = {"artifact_kind": "apk"},
            platform = "android",
        ),
    ]

android_package = rule(
    implementation = _android_package_impl,
    attrs = {
        "apk": attr.label(
            doc = "android_binary (or any target producing a .apk).",
            mandatory = True,
        ),
    },
    doc = "Exposes an APK as AppPackageInfo.",
)

def _application_identity_aspect_impl(target, ctx):
    # android_application requires applicationId in manifest_values but does
    # not expose it through a provider; aspects can read the rule's attributes.
    manifest_values = getattr(ctx.rule.attr, "manifest_values", None)
    if not manifest_values:
        return []
    application_id = manifest_values.get("applicationId", "")
    if not application_id:
        return []
    return [AppMetadataInfo(
        entitlements = None,
        identity = application_id,
        manifest = None,
    )]

_application_identity_aspect = aspect(
    implementation = _application_identity_aspect_impl,
    doc = "Reads the applicationId attribute of android_application.",
)

def _android_bundle_impl(ctx):
    bundle = ctx.attr.application[AndroidBundleInfo]
    aab = bundle.unsigned_aab

    groups = {"aab": depset([aab])}
    if ctx.attr.deploy_script:
        executable = ctx.attr.application[DefaultInfo].files_to_run.executable
        if not executable:
            fail("%s does not produce a deploy script" % ctx.attr.application.label)
        groups["deploy_script"] = depset([executable])

    providers = [
        DefaultInfo(files = depset([aab])),
        OutputGroupInfo(**groups),
        AppPackageInfo(
            artifact = aab,
            metadata = {"artifact_kind": "aab"},
            platform = "android",
        ),
    ]
    if AppMetadataInfo in ctx.attr.application:
        providers.append(ctx.attr.application[AppMetadataInfo])
    return providers

android_bundle = rule(
    implementation = _android_bundle_impl,
    attrs = {
        "application": attr.label(
            aspects = [_application_identity_aspect],
            doc = "android_application target.",
            mandatory = True,
            providers = [AndroidBundleInfo],
        ),
        "deploy_script": attr.bool(
            default = False,
            doc = "Expose the generated deploy script in the deploy_script output group.",
        ),
    },
    doc = "Exposes an unsigned AAB from android_application as AppPackageInfo.",
)
