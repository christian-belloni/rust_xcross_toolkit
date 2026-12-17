"""Read-only store status reports."""

load("@rules_shell//shell:sh_binary.bzl", "sh_binary")
load("//rust_xcross_toolkit/deploy:providers.bzl", "AppPackageInfo", "StoreCredentialsInfo")
load("//rust_xcross_toolkit/deploy/store:toolchain.bzl", "STORE_UPLOAD_TOOLCHAIN_TYPE")

StoreStatusInfo = provider(
    doc = "A store status report.",
    fields = {
        "identity": "str: application identity",
        "json": "File: the JSON report",
        "store": "str: play, appstore or windows",
    },
)

_STORE_BY_KIND = {
    "aab": "play",
    "apk": "play",
    "dmg": "appstore",
    "ipa": "appstore",
    "msix": "windows",
    "msixbundle": "windows",
    "pkg": "appstore",
}

def _store_status_impl(ctx):
    package = ctx.attr.artifact[AppPackageInfo] if ctx.attr.artifact else None

    store = ctx.attr.store
    identity = ctx.attr.identity
    if package:
        kind = package.metadata.get("artifact_kind")
        if not store:
            store = _STORE_BY_KIND.get(kind, "")
        if not identity:
            identity = package.metadata.get("identity", "")
    if not store:
        fail("store_status '%s': cannot infer a store; set store" % ctx.label.name)

    # Without the artifact (and its manifest/bundle) the identity must be given.
    has_artifact = package and ctx.attr.artifact_details
    if store in ["play", "appstore"] and not identity and not has_artifact:
        fail("store_status '%s': %s status without an artifact needs identity" % (ctx.label.name, store))
    if store == "windows" and not ctx.attr.application_id:
        fail("store_status '%s': windows status needs application_id" % ctx.label.name)

    out = ctx.actions.declare_file(ctx.label.name + ".status.json")

    args = ctx.actions.args()
    args.add("status")
    args.add("--store", store)
    if has_artifact:
        args.add("--artifact", package.artifact)
    if identity:
        args.add("--identity", identity)
    if ctx.attr.application_id:
        args.add("--application-id", ctx.attr.application_id)
    args.add("--output", out)

    inputs = [package.artifact] if has_artifact else []
    if ctx.attr.credentials:
        credentials = ctx.attr.credentials[StoreCredentialsInfo]
        key = credentials.files.get("service_account") or credentials.files.get("api_key")
        if key:
            args.add("--credentials", key)
            inputs.append(key)

        # Literal identifiers win over environment variable names.
        for role, value_flag, env_flag in [
            ("issuer_id", "--issuer-id", "--issuer-env"),
            ("key_id", "--key-id", "--key-id-env"),
        ]:
            if credentials.values.get(role):
                args.add(value_flag, credentials.values[role])
            elif credentials.env.get(role):
                args.add(env_flag, credentials.env[role])

    ctx.actions.run(
        inputs = inputs,
        executable = ctx.toolchains[STORE_UPLOAD_TOOLCHAIN_TYPE].upload,
        arguments = [args],
        outputs = [out],
        mnemonic = "StoreStatus",
        progress_message = "Reading %s store status for %%{label}" % store,
    )

    return [
        DefaultInfo(files = depset([out])),
        StoreStatusInfo(identity = identity, json = out, store = store),
    ]

_store_status = rule(
    implementation = _store_status_impl,
    attrs = {
        "application_id": attr.string(
            doc = "Microsoft Store application id (windows).",
        ),
        "artifact": attr.label(
            doc = "Package to inspect. Optional: omit it to query by identity without building the app.",
            providers = [AppPackageInfo],
        ),
        "artifact_details": attr.bool(
            default = True,
            doc = "Whether to pass the artifact to the status action (size, digest, manifest identity and the App Store capability check). Set to False to avoid building the app; ignored when there is no artifact.",
        ),
        "credentials": attr.label(
            doc = "Store credentials (used once store APIs are queried).",
            providers = [StoreCredentialsInfo],
        ),
        "identity": attr.string(
            doc = "Application identity (package name, bundle id or MSIX identity); overrides the artifact metadata.",
        ),
        "store": attr.string(
            doc = "Store override; inferred from the artifact kind when empty. Required without an artifact.",
            values = [
                "",
                "appstore",
                "play",
                "windows",
            ],
        ),
    },
    doc = "Produces a JSON status report for an artifact's store entry.",
    toolchains = [STORE_UPLOAD_TOOLCHAIN_TYPE],
)

def store_status(name, artifact = None, identity = "", credentials = None, store = "", **kwargs):
    """Declares a status report and a runnable summary.

    Args:
        name: Target name.
        artifact: Package to inspect. Omit it to query by identity without
            building the app.
        identity: Application identity; overrides the artifact metadata.
        credentials: Optional store credentials.
        store: Optional store override; required without an artifact.
        **kwargs: Forwarded to the status rule (e.g. artifact_details).
    """
    _store_status(
        name = name,
        artifact = artifact,
        credentials = credentials,
        identity = identity,
        store = store,
        **kwargs
    )
    sh_binary(
        name = name + "_summary",
        srcs = [Label("//rust_xcross_toolkit/deploy/store:summary.sh")],
        data = [
            ":" + name,
            Label("//tools/store_upload:store_upload"),
        ],
        env = {
            "STATUS_FILE": "$(rootpath :%s)" % name,
            "STORE_UPLOAD": "$(rootpath //tools/store_upload:store_upload)",
        },
        tags = ["manual"] + kwargs.get("tags", []),
    )

def play_status(name, artifact = None, identity = "", credentials = None, **kwargs):
    """Status report for the Play Store."""
    store_status(name = name, artifact = artifact, identity = identity, credentials = credentials, store = "play", **kwargs)

def appstore_status(name, artifact = None, identity = "", credentials = None, **kwargs):
    """Status report for the App Store."""
    store_status(name = name, artifact = artifact, identity = identity, credentials = credentials, store = "appstore", **kwargs)

def microsoft_store_status(name, application_id, artifact = None, identity = "", credentials = None, **kwargs):
    """Status report for the Microsoft Store."""
    store_status(
        name = name,
        artifact = artifact,
        identity = identity,
        application_id = application_id,
        credentials = credentials,
        store = "windows",
        **kwargs
    )
