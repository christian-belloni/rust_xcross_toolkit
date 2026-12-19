load("//rust_xcross_toolkit/secret_store:apple.bzl", "apple_profile", "apple_signing", "apple_signing_config")
load("//rust_xcross_toolkit/secret_store:defs.bzl", "secret_file")
load("//rust_xcross_toolkit/signing:config.bzl", "signing_config")
load("//rust_xcross_toolkit/store:credentials.bzl", "appstore_credentials")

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

appstore_credentials(
    name = "appstore_credentials",
    api_key = "//examples/secret_store/fixtures:apple/asc-key.p8",
    issuer_id = "00000000-0000-0000-0000-000000000000",
    key_id = "TESTKEY123",
)
