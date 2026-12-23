load("//rust_xcross_toolkit/uniffi:defs.bzl", "uniffi_library")

package(default_visibility = ["//examples/uniffi_tree:__subpackages__"])

uniffi_library(
    name = "app",
    srcs = ["src/lib.rs"],
    compile_data = ["Cargo.toml"],
    crate_name = "tree_app",
    languages = ["swift"],
    uniffi_toml = "//examples/uniffi_tree:uniffi.toml",
    deps = [
        "//examples/uniffi_tree/core",
        "@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi",
    ],
)
