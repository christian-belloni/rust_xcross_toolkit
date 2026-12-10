load("//tools:defs.bzl", "uniffi_bindgen_tool")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

uniffi_bindgen_tool(
    name = "uniffi_bindgen",
    deps = ["@uniffi_bindgen_crates//:uniffi"],
)
