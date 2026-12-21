"""Providers for signing rules."""

SigningInfo = provider(
    doc = "Signing credentials and parameters.",
    fields = {
        "certificate": "File: the signing certificate.",
        "extra": "dict: platform-specific parameters.",
        "identity": "str: certificate subject or signing identity.",
        "password_env": "str: environment variable holding the certificate password.",
        "password_file": "File or None: password file passed as an action input (from password_file).",
        "password_path": "str: path to a password file read at execution time (an input when it comes from password_file).",
        "platform": "str: windows, android or apple.",
        "timestamp_url": "str: RFC3161 timestamp server, or empty.",
    },
)

def signing_info_from_apple(apple):
    """Converts an Apple codesigning provider into the generic signing provider.

    Args:
        apple: an `AppleSigningInfo` value from `@rules_apple_codesign`.

    Returns:
        The equivalent `SigningInfo`.
    """
    return SigningInfo(
        certificate = apple.certificate,
        extra = {"keychain": apple.keychain},
        identity = apple.identity,
        password_env = apple.password_env,
        password_file = apple.password_file,
        password_path = apple.password_path,
        platform = "apple",
        timestamp_url = apple.timestamp_url,
    )
