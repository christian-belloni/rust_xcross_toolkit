"""Providers shared by the deployment rules."""

AppPackageInfo = provider(
    doc = "A packaged application artifact.",
    fields = {
        "artifact": "File: the packaged archive.",
        "metadata": "dict: package metadata (version, identity, ...).",
        "platform": "str: android, ios, macos or windows.",
    },
)
