"""Implementation of the store status."""

load("@rules_shell//shell:sh_binary.bzl", "sh_binary")
load("//rust_xcross_toolkit/packaging:providers.bzl", "AppMetadataInfo", "AppPackageInfo")
load("//rust_xcross_toolkit/store:providers.bzl", "StoreCredentialsInfo")
load("//toolchains:store_toolchain.bzl", "STORE_UPLOAD_TOOLCHAIN_TYPE")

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
    package = ctx.attr.artifact[AppPackageInfo]

    # The packaging rules forward analysis-time metadata, so the artifact's
    # output is never requested: only its providers are read.
    store = ctx.attr.store
    identity = ctx.attr.identity
    entitlements = None
    manifest = None
    if AppMetadataInfo in ctx.attr.artifact:
        app_metadata = ctx.attr.artifact[AppMetadataInfo]
        if not identity:
            identity = app_metadata.identity
        entitlements = app_metadata.entitlements
        manifest = app_metadata.manifest

    kind = package.metadata.get("artifact_kind")
    if not store:
        store = _STORE_BY_KIND.get(kind, "")
    if not identity:
        identity = package.metadata.get("identity", "")
    if not store:
        fail("store_status '%s': cannot infer a store from %s; set store" % (ctx.label.name, kind))

    # The application is never built, so the identity must come from a
    # provider, the metadata or the identity attribute. Play can also read it
    # from the merged manifest at execution time.
    can_read_identity = bool(manifest) and store == "play"
    if store in ["play", "appstore"] and not identity and not can_read_identity:
        fail("store_status '%s': %s status needs an identity (set identity or use a packaging rule that provides one)" % (
            ctx.label.name,
            store,
        ))
    if store == "windows" and not ctx.attr.application_id:
        fail("store_status '%s': windows status needs application_id" % ctx.label.name)

    out = ctx.actions.declare_file(ctx.label.name + ".status.json")

    args = ctx.actions.args()
    args.add("status")
    args.add("--store", store)
    if identity:
        args.add("--identity", identity)
    if ctx.attr.application_id:
        args.add("--application-id", ctx.attr.application_id)
    if entitlements:
        args.add("--entitlements", entitlements)
    if manifest and not identity:
        args.add("--manifest", manifest)
    args.add("--output", out)

    inputs = []
    if entitlements:
        inputs.append(entitlements)
    if manifest and not identity:
        inputs.append(manifest)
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
            doc = "Package to inspect. Its output is never built; only its providers are read.",
            mandatory = True,
            providers = [AppPackageInfo],
        ),
        "credentials": attr.label(
            doc = "Store credentials (used once store APIs are queried).",
            providers = [StoreCredentialsInfo],
        ),
        "identity": attr.string(
            doc = "Application identity (package name, bundle id or MSIX identity); overrides the artifact metadata.",
        ),
        "store": attr.string(
            doc = "Store override; inferred from the artifact kind when empty.",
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

def _store_upload_tool_impl(ctx):
    tool = ctx.toolchains[STORE_UPLOAD_TOOLCHAIN_TYPE].upload_file
    return [DefaultInfo(files = depset([tool]))]

_store_upload_tool = rule(
    implementation = _store_upload_tool_impl,
    doc = "Exposes the store toolchain's executable as a file for helper scripts.",
    toolchains = [STORE_UPLOAD_TOOLCHAIN_TYPE],
)

def store_status(name, artifact, identity = "", credentials = None, store = "", **kwargs):
    """Declares a status report and a runnable summary.

    Args:
        name: Target name.
        artifact: Package to inspect. Only its providers are read; the package
            is never built.
        identity: Application identity; overrides the packaging metadata.
        credentials: Optional store credentials.
        store: Optional store override.
        **kwargs: Forwarded to the status rule.
    """
    _store_status(
        name = name,
        artifact = artifact,
        credentials = credentials,
        identity = identity,
        store = store,
        **kwargs
    )
    _store_upload_tool(name = name + "_tool")
    sh_binary(
        name = name + "_summary",
        srcs = [Label("//rust_xcross_toolkit/store/private:summary.sh")],
        data = [
            ":" + name,
            ":" + name + "_tool",
        ],
        env = {
            "STATUS_FILE": "$(rootpath :%s)" % name,
            "STORE_UPLOAD": "$(rootpath :%s_tool)" % name,
        },
        tags = ["manual"] + kwargs.get("tags", []),
    )

def play_status(name, artifact, identity = "", credentials = None, **kwargs):
    """Status report for the Play Store."""
    store_status(name = name, artifact = artifact, identity = identity, credentials = credentials, store = "play", **kwargs)

def appstore_status(name, artifact, identity = "", credentials = None, **kwargs):
    """Status report for the App Store."""
    store_status(name = name, artifact = artifact, identity = identity, credentials = credentials, store = "appstore", **kwargs)

def microsoft_store_status(name, application_id, artifact, identity = "", credentials = None, **kwargs):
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

visibility([
    "//docs:__pkg__",
    "//rust_xcross_toolkit/store:__pkg__",
])
