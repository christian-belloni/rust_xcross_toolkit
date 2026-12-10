load("//rust_xcross_toolkit:defs.bzl", "uniffi_kotlin_library", "uniffi_library", "uniffi_swift_library")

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
    deps = ["@uniffi_bindgen_crates//:uniffi"],
)

uniffi_swift_library(
    name = "hello_world_swift",
    library = ":hello_world",
    module_name = "hello_world",
)

uniffi_kotlin_library(
    name = "hello_world_kotlin",
    library = ":hello_world",
)
