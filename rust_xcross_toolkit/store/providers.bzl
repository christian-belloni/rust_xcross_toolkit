"""Providers for store uploads."""

StoreCredentialsInfo = provider(
    doc = "Credentials for a store publisher.",
    fields = {
        "env": "dict[str, str]: environment variable names for secret values by role",
        "files": "dict[str, File]: credential files by role",
        "store": "str: play, appstore or windows",
        "values": "dict[str, str]: non-secret literal values by role (issuer_id, key_id, keychain_profile)",
    },
)

StoreUploadInfo = provider(
    doc = "A validated store upload plan.",
    fields = {
        "artifact": "File: the package to upload",
        "plan": "File: the JSON upload plan",
        "store": "str: play, appstore or windows",
    },
)
