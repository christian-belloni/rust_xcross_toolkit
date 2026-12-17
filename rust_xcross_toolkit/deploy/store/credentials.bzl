"""Store credential declarations.

`store_credentials` is the low-level rule; the per-store macros set the store
and the canonical credential roles for you.
"""

load(":providers.bzl", "StoreCredentialsInfo")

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

def play_credentials(name, service_account, **kwargs):
    """Declares Google Play credentials from a service account JSON key.

    Args:
        name: Target name.
        service_account: The service account JSON key file.
        **kwargs: Forwarded to `store_credentials` (e.g. tags, visibility).
    """
    store_credentials(
        name = name,
        files = {service_account: "service_account"},
        store = "play",
        **kwargs
    )

def appstore_credentials(name, api_key, issuer_id_env = None, key_id_env = None, **kwargs):
    """Declares App Store Connect credentials from an API key.

    Args:
        name: Target name.
        api_key: The App Store Connect API key (`.p8` file).
        issuer_id_env: Environment variable holding the issuer ID.
        key_id_env: Environment variable holding the key ID.
        **kwargs: Forwarded to `store_credentials` (e.g. tags, visibility).
    """
    env = {}
    if issuer_id_env:
        env["issuer_id"] = issuer_id_env
    if key_id_env:
        env["key_id"] = key_id_env
    store_credentials(
        name = name,
        env = env,
        files = {api_key: "api_key"},
        store = "appstore",
        **kwargs
    )

def microsoft_store_credentials(name, azure, **kwargs):
    """Declares Microsoft Store credentials from an Entra application JSON file.

    The JSON file holds `tenant_id`, `client_id` and `client_secret`.

    Args:
        name: Target name.
        azure: The Entra application credentials JSON file.
        **kwargs: Forwarded to `store_credentials` (e.g. tags, visibility).
    """
    store_credentials(
        name = name,
        files = {azure: "azure"},
        store = "windows",
        **kwargs
    )
