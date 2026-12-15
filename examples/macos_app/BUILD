load("@rules_apple//apple:macos.bzl", "macos_application")
load("@rules_python//python:defs.bzl", "py_test")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load("@rules_swift//swift:swift.bzl", "swift_library")
load("//rust_xcross_toolkit/deploy/apple:macos.bzl", "macos_dmg", "macos_pkg")
load("//rust_xcross_toolkit/deploy/apple:notarization.bzl", "notarize", "notary_credentials")
load("//rust_xcross_toolkit/deploy/store:upload.bzl", "appstore_upload", "store_credentials")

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
    identifier = "com.example.helloworld",
    tags = ["manual"],
    version = "1.0",
)

macos_dmg(
    name = "app_dmg",
    application = ":app",
    tags = ["manual"],
    volume_name = "Hello",
)

sh_test(
    name = "package_test",
    srcs = ["verify.sh"],
    data = [
        ":app_dmg",
        ":app_pkg",
        ":dmg_notarized",
        ":pkg_notarized",
    ],
    env = {
        "DMG": "$(rootpath :app_dmg)",
        "DMG_NOTARIZED": "$(rootpath :dmg_notarized)",
        "PKG": "$(rootpath :app_pkg)",
        "PKG_NOTARIZED": "$(rootpath :pkg_notarized)",
    },
    tags = ["manual"],
)

notary_credentials(
    name = "notary_credentials",
    api_key = "signing/dummy.p8",
    issuer_id = "test-issuer",
    key_id = "test-key",
)

# dry_run copies the artifacts; real notarization needs Apple credentials.
notarize(
    name = "pkg_notarized",
    credentials = ":notary_credentials",
    dry_run = True,
    package = ":app_pkg",
)

notarize(
    name = "dmg_notarized",
    credentials = ":notary_credentials",
    dry_run = True,
    package = ":app_dmg",
)

store_credentials(
    name = "appstore_credentials",
    files = {"signing/dummy.p8": "api_key"},
    store = "appstore",
)

appstore_upload(
    name = "appstore_plan",
    artifact = ":app_pkg",
    credentials = ":appstore_credentials",
    settings = {"bundle_id": "com.example.helloworld"},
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
