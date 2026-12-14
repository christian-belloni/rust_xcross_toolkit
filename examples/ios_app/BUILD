load("@rules_apple//apple:ios.bzl", "ios_application", "ios_ui_test")
load("@rules_swift//swift:swift.bzl", "swift_library")
load("//rust_xcross_toolkit:defs.bzl", "uniffi_library", "uniffi_swift_library")
load("//rust_xcross_toolkit/deploy/apple:packaging.bzl", "ios_package")
load("//rust_xcross_toolkit/deploy/store:upload.bzl", "appstore_upload", "store_credentials")

package(default_visibility = ["//visibility:public"])

# Build/run for the iOS simulator, e.g.:
#   bazel test //examples/ios_app:ui_test \
#     --platforms=@apple_support//platforms:ios_sim_arm64
uniffi_library(
    name = "math",
    srcs = ["src/lib.rs"],
    # The uniffi proc-macros read Cargo.toml to derive package metadata.
    compile_data = ["Cargo.toml"],
    crate_name = "math",
    languages = ["swift"],
    deps = ["@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi"],
)

uniffi_swift_library(
    name = "math_swift",
    library = ":math",
    module_name = "math",
)

swift_library(
    name = "app_lib",
    srcs = ["App/HelloApp.swift"],
    deps = [":math_swift"],
)

ios_application(
    name = "app",
    bundle_id = "com.example.helloworld",
    families = ["iphone"],
    infoplists = ["App/Info.plist"],
    minimum_os_version = "15.0",
    tags = ["manual"],
    deps = [":app_lib"],
)

# Needs an iOS platform, e.g. --platforms=@build_bazel_apple_support//platforms:ios_sim_arm64
ios_package(
    name = "app_package",
    application = ":app",
    dsyms = True,
    tags = ["manual"],
)

store_credentials(
    name = "appstore_credentials",
    files = {"signing/dummy.p8": "api_key"},
    store = "appstore",
    tags = ["manual"],
)

appstore_upload(
    name = "appstore_plan",
    artifact = ":app_package",
    credentials = ":appstore_credentials",
    settings = {"bundle_id": "com.example.helloworld"},
    tags = ["manual"],
)

swift_library(
    name = "ui_test_lib",
    testonly = True,
    srcs = ["UITests/HelloWorldUITests.swift"],
)

ios_ui_test(
    name = "ui_test",
    minimum_os_version = "15.0",
    tags = ["manual"],
    test_host = ":app",
    deps = [":ui_test_lib"],
)
