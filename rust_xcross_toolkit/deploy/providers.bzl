"""Providers shared by the deployment rules."""

AppPackageInfo = provider(
    doc = "A packaged application artifact.",
    fields = {
        "artifact": "File: the packaged archive.",
        "metadata": "dict: package metadata (version, identity, ...).",
        "platform": "str: android, ios, macos or windows.",
    },
)

AppMetadataInfo = provider(
    doc = "Analysis-time application metadata forwarded by packaging rules.",
    fields = {
        "entitlements": "File or None: entitlements used for signing.",
        "identity": "str: bundle or package identity.",
        "manifest": "File or None: merged Android manifest.",
    },
)

StoreCredentialsInfo = provider(
    doc = "Credentials for a store publisher.",
    fields = {
        "env": "dict[str, str]: environment variable names for secret values by role",
        "files": "dict[str, File]: credential files by role",
        "store": "str: play, appstore or windows",
        "values": "dict[str, str]: non-secret literal values by role (issuer_id, key_id, keychain_profile)",
    },
)

SigningInfo = provider(
    doc = "Signing credentials and parameters.",
    fields = {
        "certificate": "File: the signing certificate.",
        "extra": "dict: platform-specific parameters.",
        "identity": "str: certificate subject or signing identity.",
        "password_env": "str: environment variable holding the certificate password.",
        "password_path": "str: path to a password file read at execution time (not an input).",
        "platform": "str: windows, android or apple.",
        "timestamp_url": "str: RFC3161 timestamp server, or empty.",
    },
)
