load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("@rules_rs//rs:rust_test.bzl", "rust_test")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

rust_binary(
    name = "store_upload",
    srcs = ["src/main.rs"],
    crate_name = "store_upload",
    edition = "2024",
    visibility = ["//visibility:public"],
    deps = [
        "@store_upload_crates//serde_json",
        "@store_upload_crates//sha2",
    ],
)

rust_test(
    name = "store_upload_test",
    srcs = ["src/main.rs"],
    crate_name = "store_upload",
    edition = "2024",
    deps = [
        "@store_upload_crates//serde_json",
        "@store_upload_crates//sha2",
    ],
)
