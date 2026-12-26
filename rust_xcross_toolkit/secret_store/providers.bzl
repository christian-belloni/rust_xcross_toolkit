"""Providers for secret store rules."""

AppleSigningInfo = provider(
    doc = "Apple signing material assembled from the secret conventions.",
    fields = {
        "application_certificate": "File or None: Developer ID Application certificate.",
        "application_password": "File or None: its password file.",
        "asc_issuer_id": "str: App Store Connect issuer id, or empty.",
        "asc_key": "File or None: App Store Connect API key.",
        "asc_key_id": "str: App Store Connect key id, or empty.",
        "bundle_id": "str: application bundle id.",
        "installer_certificate": "File or None: Developer ID Installer certificate.",
        "installer_password": "File or None: its password file.",
        "team_id": "str: Apple team id.",
    },
)

AppStoreProfileInfo = provider(
    doc = "App Store provisioning profile.",
    fields = {"profile": "File: the .mobileprovision"},
)

DevelopmentProfileInfo = provider(
    doc = "Development provisioning profile.",
    fields = {"profile": "File: the .mobileprovision"},
)

AdHocProfileInfo = provider(
    doc = "Ad Hoc provisioning profile.",
    fields = {"profile": "File: the .mobileprovision"},
)

MacAppStoreProfileInfo = provider(
    doc = "macOS App Store provisioning profile.",
    fields = {"profile": "File: the .provisionprofile"},
)

MacDevelopmentProfileInfo = provider(
    doc = "macOS development provisioning profile.",
    fields = {"profile": "File: the .provisionprofile"},
)

MacDirectProfileInfo = provider(
    doc = "macOS direct distribution (Developer ID) provisioning profile.",
    fields = {"profile": "File: the .provisionprofile"},
)

AndroidSigningInfo = provider(
    doc = "Android signing material assembled from the secret conventions.",
    fields = {
        "key_alias": "str: key alias inside the keystore.",
        "key_password": "File or None: key password file.",
        "keystore": "File or None: the keystore.",
        "play_service_account": "File or None: Google Play service account JSON.",
        "store_password": "File or None: keystore password file.",
        "upload_certificate": "File or None: the certificate Google Play expects for uploads.",
    },
)
