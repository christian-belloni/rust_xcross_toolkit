load("@rules_apple//apple:macos.bzl", "macos_application")
load("@rules_python//python:defs.bzl", "py_test")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load("@rules_swift//swift:swift.bzl", "swift_library")
load("//rust_xcross_toolkit/packaging:apple.bzl", "macos_dmg", "macos_pkg")
load("//rust_xcross_toolkit/signing:apple.bzl", "notarize", "sign_macos")
load("//rust_xcross_toolkit/signing:config.bzl", "signing_config")
load("//rust_xcross_toolkit/store:credentials.bzl", "appstore_credentials")
load("//rust_xcross_toolkit/store:upload.bzl", "appstore_upload")

package(default_visibility = ["//visibility:public"])

swift_library(
    name = "app_lib",
    srcs = ["App/HelloApp.swift"],
)

# macOS packaging tools are exec-constrained to macOS, so these targets are
# tagged manual to keep wildcard builds working on other hosts.
macos_application(
    name = "app",
    bundle_id = "com.example.helloworld",
    infoplists = ["App/Info.plist"],
    minimum_os_version = "12.0",
    tags = ["manual"],
    deps = [":app_lib"],
)

macos_pkg(
    name = "app_pkg",
    application = ":app",
    tags = ["manual"],
)

# Throwaway code-signing certificate (examples/macos_app/signing/test.p12,
# password in .bazelrc). Timestamping is disabled so the test needs no network.
signing_config(
    name = "app_signing",
    certificate = "signing/test.p12",
    identity = "Codesign Test",
    password_env = "MACOS_SIGNING_PASSWORD",
    timestamp_url = "none",
)

macos_pkg(
    name = "app_pkg_signed",
    application = ":app",
    application_signing = ":app_signing",
    tags = ["manual"],
)

macos_dmg(
    name = "app_dmg",
    application = ":app",
    tags = ["manual"],
    volume_name = "Hello",
)

# Same payload re-signing as app_pkg_signed, before the disk image is built.
macos_dmg(
    name = "app_dmg_signed",
    application = ":app",
    application_signing = ":app_signing",
    tags = ["manual"],
    volume_name = "Hello",
)

# Signs the disk image through the toolchain's codesign wrapper.
sign_macos(
    name = "dmg_signed",
    package = ":app_dmg",
    signing = ":app_signing",
    tags = ["manual"],
)

filegroup(
    name = "pkg_notarized_staging",
    srcs = [":pkg_notarized"],
    output_group = "staging",
)

sh_test(
    name = "package_test",
    srcs = ["verify.sh"],
    data = [
        ":app_dmg",
        ":app_dmg_signed",
        ":app_pkg",
        ":app_pkg_signed",
        ":dmg_notarized",
        ":dmg_signed",
        ":pkg_notarized",
        ":pkg_notarized_staging",
    ],
    env = {
        "DMG": "$(rootpath :app_dmg)",
        "DMG_PAYLOAD_SIGNED": "$(rootpath :app_dmg_signed)",
        "DMG_NOTARIZED": "$(rootpath :dmg_notarized)",
        "DMG_SIGNED": "$(rootpath :dmg_signed)",
        "PKG": "$(rootpath :app_pkg)",
        "PKG_NOTARIZED": "$(rootpath :pkg_notarized)",
        "PKG_STAGING": "$(rootpath :pkg_notarized_staging)",
        "PKG_SIGNED": "$(rootpath :app_pkg_signed)",
    },
    tags = ["manual"],
)

# One credential target serves both notarization and store uploads.
appstore_credentials(
    name = "appstore_credentials",
    api_key = "signing/dummy.p8",
    issuer_id = "test-issuer",
    key_id = "test-key",
)

# dry_run copies the artifacts; real notarization needs Apple credentials.
notarize(
    name = "pkg_notarized",
    credentials = ":appstore_credentials",
    dry_run = True,
    package = ":app_pkg",
)

notarize(
    name = "dmg_notarized",
    credentials = ":appstore_credentials",
    dry_run = True,
    package = ":app_dmg",
)

appstore_upload(
    name = "appstore_plan",
    artifact = ":app_pkg",
    credentials = ":appstore_credentials",
    tags = ["manual"],
)

py_test(
    name = "appstore_plan_test",
    srcs = ["appstore_plan_test.py"],
    args = [
        "$(rootpath :appstore_plan)",
        "$(rootpath :app_pkg)",
    ],
    data = [
        ":app_pkg",
        ":appstore_plan",
    ],
    main = "appstore_plan_test.py",
    tags = ["manual"],
)

# Publishes to the real App Store; requires the .p8 key, issuer/key ids and network.
sh_test(
    name = "appstore_publish_test",
    srcs = ["appstore_publish.sh"],
    data = [
        ":appstore_plan",
        "//tools/store_upload",
    ],
    env = {
        "PLAN": "$(rootpath :appstore_plan)",
        "STORE_UPLOAD": "$(rootpath //tools/store_upload:store_upload)",
    },
    env_inherit = [
        "APPSTORE_ISSUER_ID",
        "APPSTORE_KEY_ID",
        "APPSTORE_KEY_PATH",
    ],
    tags = [
        "local",
        "manual",
        "requires-network",
    ],
)
