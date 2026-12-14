"""Providers for store uploads."""

StoreCredentialsInfo = provider(
    doc = "Credentials for a store publisher.",
    fields = {
        "env": "dict[str, str]: environment variable names for secrets",
        "files": "dict[str, File]: credential files by role",
        "store": "str: play, appstore or windows",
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
