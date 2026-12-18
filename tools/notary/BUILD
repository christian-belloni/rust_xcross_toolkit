load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("@rules_rs//rs:rust_test.bzl", "rust_test")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

_DEPS = [
    "@notary_crates//chrono",
    "@notary_crates//hmac",
    "@notary_crates//jsonwebtoken",
    "@notary_crates//serde_json",
    "@notary_crates//sha2",
    "@notary_crates//tempfile",
    "@notary_crates//ureq",
]

rust_binary(
    name = "notary",
    srcs = ["src/main.rs"],
    crate_name = "notary",
    edition = "2024",
    visibility = ["//visibility:public"],
    deps = _DEPS,
)

rust_test(
    name = "notary_test",
    srcs = ["src/main.rs"],
    compile_data = ["testdata/test_key.p8"],
    crate_name = "notary",
    edition = "2024",
    deps = _DEPS,
)
