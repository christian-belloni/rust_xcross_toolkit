load("//rust_xcross_toolkit/secret_store:android.bzl", "android_signing", "android_signing_config_from_secrets", "play_credentials_from_signing")
load("//rust_xcross_toolkit/secret_store:apple.bzl", "apple_profile", "apple_signing", "apple_signing_config", "appstore_credentials_from_signing")
load("//rust_xcross_toolkit/secret_store:defs.bzl", "secret_file")
load("//rust_xcross_toolkit/signing:config.bzl", "signing_config")

package(default_visibility = ["//visibility:public"])

# In a real project @app_secrets comes from the `secrets` module extension:
#   secrets.team(name = "app_secrets", team = "my_team", all = True)
#   use_repo(secrets, "app_secrets")
# The committed fixtures stand in for it so this example builds hermetically.
secret_file(
    name = "certificate",
    actual = "//examples/secret_store/fixtures:apple/developer-id-installer.p12",
)

# Manual pairing: any file label works.
signing_config(
    name = "signing",
    certificate = ":certificate",
    identity = "Developer ID Installer: Example (TEAM1234)",
    password_file = "//examples/secret_store/fixtures:apple/developer-id-installer.password",
    platform = "apple",
)

# Convention pairing: bundle id + team id select everything by name.
apple_signing(
    name = "signing_material",
    asc_issuer_id = "00000000-0000-0000-0000-000000000000",
    asc_key_id = "TESTKEY123",
    bundle_id = "com.example.app",
    require = [
        "application",
        "app-store",
    ],
    secrets = "//examples/secret_store/fixtures:all",
    team_id = "TEAM1234",
)

apple_signing_config(
    name = "installer_signing",
    identity = "Developer ID Installer: Example (TEAM1234)",
    role = "installer",
    signing = ":signing_material",
)

apple_profile(
    name = "appstore_profile",
    kind = "app-store",
    signing = ":signing_material",
)

apple_profile(
    name = "mac_app_store_profile",
    kind = "mac-app-store",
    signing = ":signing_material",
)

apple_profile(
    name = "mac_direct_profile",
    kind = "mac-direct",
    signing = ":signing_material",
)

# Expiry validation: fails when the profile has less than a month left.
apple_profile(
    name = "appstore_profile_expiry",
    kind = "app-store",
    min_days = 30,
    signing = ":signing_material",
)

# The metadata JSON (expiry, bundle, team, certificates) is an output group.
filegroup(
    name = "appstore_profile_metadata",
    srcs = [":appstore_profile"],
    output_group = "metadata",
)

# The same material also feeds the App Store Connect credentials.
appstore_credentials_from_signing(
    name = "appstore_credentials",
    signing = ":signing_material",
)

# Android: one team keystore signs many applications; the alias is required.
android_signing(
    name = "android_material",
    key_alias = "upload",
    secrets = "//examples/secret_store/fixtures:all",
)

android_signing_config_from_secrets(
    name = "android_signing",
    signing = ":android_material",
)

play_credentials_from_signing(
    name = "play_credentials",
    signing = ":android_material",
)
