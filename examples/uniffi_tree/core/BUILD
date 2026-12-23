load("@rules_rs//rs:rust_library.bzl", "rust_library")

package(default_visibility = ["//examples/uniffi_tree:__subpackages__"])

rust_library(
    name = "core",
    srcs = ["src/lib.rs"],
    compile_data = ["Cargo.toml"],
    crate_name = "tree_core",
    edition = "2024",
    deps = ["@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi"],
)
