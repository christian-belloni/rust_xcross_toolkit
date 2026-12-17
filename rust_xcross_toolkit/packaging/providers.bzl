"""Providers for packaging rules."""

AppMetadataInfo = provider(
    doc = "Analysis-time application metadata forwarded by packaging rules.",
    fields = {
        "entitlements": "File or None: entitlements used for signing.",
        "identity": "str: bundle or package identity.",
        "manifest": "File or None: merged Android manifest.",
    },
)

AppPackageInfo = provider(
    doc = "A packaged application artifact.",
    fields = {
        "artifact": "File: the packaged archive.",
        "metadata": "dict: package metadata (version, identity, ...).",
        "platform": "str: android, ios, macos or windows.",
    },
)
