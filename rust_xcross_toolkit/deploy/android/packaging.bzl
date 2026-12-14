"""Android packaging adapters.

Wraps `android_binary` (APK) and `android_application` (AAB) outputs in
`AppPackageInfo`. Feature modules are not supported yet.
"""

load("@rules_android//providers:providers.bzl", "AndroidBundleInfo")
load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo")

def _apk_from_target(target):
    for file in target[DefaultInfo].files.to_list():
        if file.basename.endswith(".apk"):
            return file
    fail("No .apk found in %s" % target.label)

def _android_package_impl(ctx):
    apk = _apk_from_target(ctx.attr.apk)

    return [
        DefaultInfo(files = depset([apk])),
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

def _android_bundle_impl(ctx):
    bundle = ctx.attr.application[AndroidBundleInfo]
    aab = bundle.unsigned_aab

    groups = {"aab": depset([aab])}
    if ctx.attr.deploy_script:
        executable = ctx.attr.application[DefaultInfo].files_to_run.executable
        if not executable:
            fail("%s does not produce a deploy script" % ctx.attr.application.label)
        groups["deploy_script"] = depset([executable])

    return [
        DefaultInfo(files = depset([aab])),
        OutputGroupInfo(**groups),
        AppPackageInfo(
            artifact = aab,
            metadata = {"artifact_kind": "aab"},
            platform = "android",
        ),
    ]

android_bundle = rule(
    implementation = _android_bundle_impl,
    attrs = {
        "application": attr.label(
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
