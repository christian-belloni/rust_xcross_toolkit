"""Providers for signing rules."""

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
