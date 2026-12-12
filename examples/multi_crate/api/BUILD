load("@rules_kotlin//kotlin:jvm.bzl", "kt_jvm_test")
load("//rust_xcross_toolkit:defs.bzl", "uniffi_kotlin_library", "uniffi_library", "uniffi_swift_library")

package(default_visibility = ["//visibility:public"])

uniffi_library(
    name = "api_bindings",
    srcs = ["src/lib.rs"],
    compile_data = ["Cargo.toml"],
    crate_name = "multi_crate_api",
    edition = "2024",
    languages = [
        "kotlin",
        "swift",
    ],
    uniffi_deps = ["//examples/multi_crate/core:core_bindings"],
    deps = [
        "//examples/multi_crate/core",
        "@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi",
    ],
)

uniffi_swift_library(
    name = "api_swift",
    library = ":api_bindings",
)

uniffi_kotlin_library(
    name = "api_kotlin",
    library = ":api_bindings",
)

kt_jvm_test(
    name = "api_kotlin_test",
    srcs = ["ApiTest.kt"],
    data = [":api_bindings_shared"],
    jvm_flags = ["-Duniffi.native=$(rootpath :api_bindings_shared)"],
    test_class = "com.example.multicrate.ApiTest",
    deps = [
        ":api_kotlin",
        "@uniffi_test_maven//:junit_junit",
    ],
)
