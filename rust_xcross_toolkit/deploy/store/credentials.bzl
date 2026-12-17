"""Store credential declarations.

`store_credentials` is the low-level rule; the per-store macros set the store
and the canonical credential roles for you.
"""

load("//rust_xcross_toolkit/deploy:providers.bzl", "StoreCredentialsInfo")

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
        values = ctx.attr.values,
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
        "values": attr.string_dict(
            doc = "Non-secret credential values by role (e.g. issuer_id, key_id, keychain_profile).",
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

def appstore_credentials(name, api_key = None, key_id = None, issuer_id = None, keychain_profile = None, **kwargs):
    """Declares App Store Connect credentials.

    Used by both `appstore_upload` and `notarize`.

    Args:
        name: Target name.
        api_key: The App Store Connect API key (`.p8` file).
        key_id: API key ID.
        issuer_id: API issuer ID; omit for individual API keys.
        keychain_profile: notarytool keychain profile, created with
            `notarytool store-credentials` (alternative to the key).
        **kwargs: Forwarded to `store_credentials` (e.g. tags, visibility).
    """
    if not api_key and not keychain_profile:
        fail("appstore_credentials '%s' needs api_key or keychain_profile" % name)
    if api_key and not key_id:
        fail("appstore_credentials '%s': api_key requires key_id" % name)

    files = {}
    if api_key:
        files[api_key] = "api_key"

    values = {}
    if key_id:
        values["key_id"] = key_id
    if issuer_id:
        values["issuer_id"] = issuer_id
    if keychain_profile:
        values["keychain_profile"] = keychain_profile

    store_credentials(
        name = name,
        files = files,
        store = "appstore",
        values = values,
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
