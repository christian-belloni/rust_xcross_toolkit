"""Store upload planning.

The `store_upload` rule produces a hermetic, diffable JSON plan for an
artifact. Publishing is a separate, non-hermetic step.
"""

load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo")
load(":providers.bzl", "StoreCredentialsInfo", "StoreUploadInfo")
load(":toolchain.bzl", "STORE_UPLOAD_TOOLCHAIN_TYPE")

_ACCEPTED_KINDS = {
    "appstore": ["ipa", "pkg"],
    "play": ["aab", "apk"],
    "windows": ["msix", "msixbundle"],
}

def _store_credentials_impl(ctx):
    files = {}
    for target, role in ctx.attr.files.items():
        outputs = target[DefaultInfo].files.to_list()
        if len(outputs) != 1:
            fail("store_credentials '%s': %s must produce exactly one file" % (ctx.label.name, role))
        files[role] = outputs[0]

    return [StoreCredentialsInfo(
        env = ctx.attr.env,
        files = files,
        store = ctx.attr.store,
    )]

store_credentials = rule(
    implementation = _store_credentials_impl,
    attrs = {
        "env": attr.string_dict(
            doc = "Secret environment variable names by role (values are never stored).",
        ),
        "files": attr.label_keyed_string_dict(
            allow_files = True,
            doc = "Credential files mapped to their role.",
        ),
        "store": attr.string(
            doc = "Store the credentials belong to.",
            mandatory = True,
            values = ["appstore", "play", "windows"],
        ),
    },
    doc = "Declares store credentials without committing secrets.",
)

def _store_upload_impl(ctx):
    package = ctx.attr.artifact[AppPackageInfo]
    credentials = ctx.attr.credentials[StoreCredentialsInfo]

    if credentials.store != ctx.attr.store:
        fail("store_upload '%s': credentials are for %s, not %s" % (
            ctx.label.name,
            credentials.store,
            ctx.attr.store,
        ))

    kind = package.metadata.get("artifact_kind")
    accepted = _ACCEPTED_KINDS[ctx.attr.store]
    if kind not in accepted:
        fail("store_upload '%s': %s accepts %s, got %s" % (
            ctx.label.name,
            ctx.attr.store,
            accepted,
            kind,
        ))

    plan = ctx.actions.declare_file(ctx.label.name + ".upload.json")

    args = ctx.actions.args()
    args.add("plan")
    args.add("--store", ctx.attr.store)
    args.add("--artifact", package.artifact)
    args.add("--output", plan)
    for key in sorted(ctx.attr.settings):
        args.add("--setting", "%s=%s" % (key, ctx.attr.settings[key]))

    ctx.actions.run(
        inputs = [package.artifact],
        executable = ctx.toolchains[STORE_UPLOAD_TOOLCHAIN_TYPE].upload,
        arguments = [args],
        outputs = [plan],
        mnemonic = "StoreUploadPlan",
        progress_message = "Planning %s upload for %%{label}" % ctx.attr.store,
    )

    return [
        DefaultInfo(files = depset([plan])),
        StoreUploadInfo(
            artifact = package.artifact,
            plan = plan,
            store = ctx.attr.store,
        ),
    ]

store_upload = rule(
    implementation = _store_upload_impl,
    attrs = {
        "artifact": attr.label(
            doc = "Package to upload.",
            mandatory = True,
            providers = [AppPackageInfo],
        ),
        "credentials": attr.label(
            doc = "Store credentials.",
            mandatory = True,
            providers = [StoreCredentialsInfo],
        ),
        "settings": attr.string_dict(
            doc = "Store-specific settings (e.g. package_name, track).",
        ),
        "store": attr.string(
            doc = "Target store.",
            mandatory = True,
            values = ["appstore", "play", "windows"],
        ),
    },
    doc = "Validates an artifact and produces a hermetic JSON upload plan.",
    toolchains = [STORE_UPLOAD_TOOLCHAIN_TYPE],
)

def play_upload(name, artifact, credentials, **kwargs):
    """Uploads an APK/AAB to the Play Store."""
    store_upload(name = name, artifact = artifact, credentials = credentials, store = "play", **kwargs)

def appstore_upload(name, artifact, credentials, **kwargs):
    """Uploads an IPA to the App Store."""
    store_upload(name = name, artifact = artifact, credentials = credentials, store = "appstore", **kwargs)

def microsoft_store_upload(name, artifact, credentials, **kwargs):
    """Uploads an MSIX to the Microsoft Store."""
    store_upload(name = name, artifact = artifact, credentials = credentials, store = "windows", **kwargs)
