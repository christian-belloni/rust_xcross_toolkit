"""Providers shared by the deployment rules."""

AppPackageInfo = provider(
    doc = "A packaged application artifact.",
    fields = {
        "artifact": "File: the packaged archive.",
        "metadata": "dict: package metadata (version, identity, ...).",
        "platform": "str: android, ios, macos or windows.",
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
