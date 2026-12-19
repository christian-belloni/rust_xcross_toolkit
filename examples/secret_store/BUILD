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
    actual = "//examples/secret_store/fixtures:certificate.p12",
)

signing_config(
    name = "signing",
    certificate = ":certificate",
    identity = "Developer ID Installer: Example (TEAM1234)",
    password_file = "//examples/secret_store/fixtures:certificate.password",
    platform = "apple",
)

appstore_credentials(
    name = "appstore_credentials",
    api_key = "//examples/secret_store/fixtures:AuthKey_TEST.p8",
    issuer_id = "00000000-0000-0000-0000-000000000000",
    key_id = "TESTKEY123",
)
