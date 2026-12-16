load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("@rules_rs//rs:rust_test.bzl", "rust_test")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

_DEPS = [
    "@store_upload_crates//jsonwebtoken",
    "@store_upload_crates//serde_json",
    "@store_upload_crates//sha2",
    "@store_upload_crates//ureq",
    "@store_upload_crates//zip",
]

rust_binary(
    name = "store_upload",
    srcs = ["src/main.rs"],
    crate_name = "store_upload",
    edition = "2024",
    visibility = ["//visibility:public"],
    deps = _DEPS,
)

rust_test(
    name = "store_upload_test",
    srcs = ["src/main.rs"],
    compile_data = [
        "testdata/AndroidManifest.apk.xml",
        "testdata/AndroidManifest.xml",
        "testdata/test_key.pem",
        "testdata/test_key_ec.pem",
    ],
    crate_name = "store_upload",
    edition = "2024",
    deps = _DEPS,
)
