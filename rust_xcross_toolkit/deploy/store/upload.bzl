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

_ALLOWED_UPLOAD_KWARGS = [
    "features",
    "tags",
    "target_compatible_with",
    "testonly",
    "visibility",
]

_STORE_SETTINGS = {
    "appstore": {"optional": ["bundle_id"], "required": []},
    "play": {"optional": ["package_name", "track"], "required": []},
    "windows": {"optional": [], "required": ["application_id", "identity"]},
}

def _validate_upload_kwargs(kwargs):
    for key in kwargs:
        if key not in _ALLOWED_UPLOAD_KWARGS:
            fail("unknown attribute '{}'; allowed: {}".format(key, _ALLOWED_UPLOAD_KWARGS))

def _validate_settings(store, settings):
    spec = _STORE_SETTINGS[store]
    allowed = spec["required"] + spec["optional"]
    for key in settings:
        if key not in allowed:
            fail("{} does not accept the '{}' setting; allowed: {}".format(store, key, allowed))
    for key in spec["required"]:
        if key not in settings:
            fail("{} requires the '{}' setting".format(store, key))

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

    settings = dict(ctx.attr.settings)
    if ctx.attr.store == "appstore" and "bundle_id" not in settings:
        identity = package.metadata.get("identity")
        if identity:
            settings["bundle_id"] = identity
    _validate_settings(ctx.attr.store, settings)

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
    for key in sorted(settings):
        args.add("--setting", "%s=%s" % (key, settings[key]))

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

def play_upload(name, artifact, credentials, package_name = None, track = "internal", **kwargs):
    """Uploads an APK/AAB to the Play Store.

    Args:
        name: Target name.
        artifact: Package to upload.
        credentials: Store credentials.
        package_name: Play application id; derived from the artifact when omitted.
        track: Release track.
        **kwargs: Allowed common attributes (tags, visibility, ...).
    """
    _validate_upload_kwargs(kwargs)
    settings = {"track": track}
    if package_name:
        settings["package_name"] = package_name
    store_upload(
        name = name,
        artifact = artifact,
        credentials = credentials,
        settings = settings,
        store = "play",
        **kwargs
    )

def appstore_upload(name, artifact, credentials, bundle_id = None, **kwargs):
    """Uploads an IPA or PKG to the App Store.

    Args:
        name: Target name.
        artifact: Package to upload.
        credentials: Store credentials.
        bundle_id: Application bundle id; derived from the artifact when omitted.
        **kwargs: Allowed common attributes (tags, visibility, ...).
    """
    _validate_upload_kwargs(kwargs)
    settings = {}
    if bundle_id:
        settings["bundle_id"] = bundle_id
    store_upload(
        name = name,
        artifact = artifact,
        credentials = credentials,
        settings = settings,
        store = "appstore",
        **kwargs
    )

def microsoft_store_upload(name, artifact, credentials, identity, application_id, **kwargs):
    """Uploads an MSIX to the Microsoft Store.

    Args:
        name: Target name.
        artifact: Package to upload.
        credentials: Store credentials.
        identity: Package identity name.
        application_id: Microsoft Store application id.
        **kwargs: Allowed common attributes (tags, visibility, ...).
    """
    _validate_upload_kwargs(kwargs)
    store_upload(
        name = name,
        artifact = artifact,
        credentials = credentials,
        settings = {
            "application_id": application_id,
            "identity": identity,
        },
        store = "windows",
        **kwargs
    )
