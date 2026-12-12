load("@rules_rs//rs:rust_library.bzl", "rust_library")
load("//rust_xcross_toolkit:defs.bzl", "uniffi_library")

package(default_visibility = ["//visibility:public"])

rust_library(
    name = "core",
    srcs = ["src/lib.rs"],
    compile_data = ["Cargo.toml"],
    crate_name = "multi_crate_core",
    edition = "2024",
    deps = ["@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi"],
)

# Bindings for the core crate; its crate root is propagated to dependents.
uniffi_library(
    name = "core_bindings",
    srcs = ["src/lib.rs"],
    compile_data = ["Cargo.toml"],
    crate_name = "multi_crate_core",
    edition = "2024",
    languages = [
        "kotlin",
        "swift",
    ],
    uniffi_toml = "uniffi.toml",
    deps = ["@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi"],
)
