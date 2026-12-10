load("@rules_kotlin//kotlin:jvm.bzl", "kt_jvm_test")
load("@rules_swift//swift:swift.bzl", "swift_test")
load("//rust_xcross_toolkit:defs.bzl", "macos_deployment_copts", "uniffi_kotlin_library", "uniffi_library", "uniffi_swift_library")

package(default_visibility = ["//visibility:public"])

uniffi_library(
    name = "hello_world",
    srcs = ["src/lib.rs"],
    # The uniffi proc-macros read Cargo.toml to derive package metadata.
    compile_data = ["Cargo.toml"],
    crate_name = "hello_world",
    crate_root = "uniffi.toml",
    languages = [
        "swift",
        "kotlin",
    ],
    # Reuses the bindgen tool's crate hub so the example stays dependency-free.
    deps = ["@uniffi_bindgen_crates//uniffi"],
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

swift_test(
    name = "hello_world_swift_test",
    srcs = ["HelloWorldTests.swift"],
    copts = macos_deployment_copts("12.0"),
    # The hermetic LLVM C++ toolchain used for Rust cannot link the Swift
    # runtime for rules_swift's internal test tools. Run this explicitly once
    # an Apple C++ toolchain is configured for the invocation.
    tags = ["manual"],
    deps = [":hello_world_swift"],
)

kt_jvm_test(
    name = "hello_world_kotlin_test",
    srcs = ["HelloWorldTest.kt"],
    data = [":hello_world_shared"],
    jvm_flags = ["-Duniffi.native=$(rootpath :hello_world_shared)"],
    test_class = "com.example.hello.HelloWorldTest",
    deps = [
        ":hello_world_kotlin",
        "@uniffi_maven//:junit_junit",
    ],
)
