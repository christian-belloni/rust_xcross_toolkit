load("@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi_bindgen_tool:data.bzl", "all_crate_deps")
load("//tools:defs.bzl", "uniffi_bindgen_tool")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

uniffi_bindgen_tool(
    name = "uniffi_bindgen",
    deps = all_crate_deps(),
)
