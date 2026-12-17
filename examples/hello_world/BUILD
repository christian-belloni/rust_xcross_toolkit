load("@rules_apple//apple:macos.bzl", "macos_unit_test")
load("@rules_kotlin//kotlin:jvm.bzl", "kt_jvm_test")
load("@rules_swift//swift:swift.bzl", "swift_library")
load("//rust_xcross_toolkit/uniffi:defs.bzl", "uniffi_android_library", "uniffi_kotlin_library", "uniffi_library", "uniffi_swift_library")

package(default_visibility = ["//visibility:public"])

uniffi_library(
    name = "hello_world",
    srcs = ["src/lib.rs"],
    # The uniffi proc-macros read Cargo.toml to derive package metadata.
    compile_data = ["Cargo.toml"],
    crate_name = "hello_world",
    languages = [
        "swift",
        "kotlin",
    ],
    uniffi_toml = "uniffi.toml",
    # Reuses the bindgen tool's crate hub so the example stays dependency-free.
    deps = ["@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi"],
)

uniffi_swift_library(
    name = "hello_world_swift",
    testonly = True,
    library = ":hello_world",
    module_name = "hello_world",
)

uniffi_kotlin_library(
    name = "hello_world_kotlin",
    library = ":hello_world",
)

uniffi_android_library(
    name = "hello_world_android",
    library = ":hello_world",
)

swift_library(
    name = "hello_world_swift_test_lib",
    testonly = True,
    srcs = ["HelloWorldTests.swift"],
    deps = [":hello_world_swift"],
    alwayslink = True,
)

macos_unit_test(
    name = "hello_world_swift_test",
    minimum_os_version = "12.0",
    deps = [":hello_world_swift_test_lib"],
)

kt_jvm_test(
    name = "hello_world_kotlin_test",
    srcs = ["HelloWorldTest.kt"],
    data = [":hello_world_kotlin_native"],
    jvm_flags = ["-Duniffi.native=$(rootpath :hello_world_kotlin_native)"],
    test_class = "com.example.hello.HelloWorldTest",
    deps = [
        ":hello_world_kotlin",
        "@uniffi_test_maven//:junit_junit",
    ],
)
