load("@rules_apple//apple:macos.bzl", "macos_application")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load("@rules_swift//swift:swift.bzl", "swift_library")
load("//rust_xcross_toolkit/deploy/apple:macos.bzl", "macos_dmg", "macos_pkg")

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
    ],
    env = {
        "DMG": "$(rootpath :app_dmg)",
        "PKG": "$(rootpath :app_pkg)",
    },
    tags = ["manual"],
)
