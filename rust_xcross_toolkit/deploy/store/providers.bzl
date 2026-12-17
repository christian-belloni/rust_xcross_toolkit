"""Providers for store uploads."""

StoreUploadInfo = provider(
    doc = "A validated store upload plan.",
    fields = {
        "artifact": "File: the package to upload",
        "plan": "File: the JSON upload plan",
        "store": "str: play, appstore or windows",
    },
)
