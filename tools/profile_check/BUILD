load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("@rules_rs//rs:rust_test.bzl", "rust_test")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

_DEPS = [
    "@profile_check_crates//apple_profile",
    "@profile_check_crates//keystore-core",
    "@profile_check_crates//keystore-pkcs12",
    "@profile_check_crates//plist",
    "@profile_check_crates//serde_json",
    "@profile_check_crates//sha2",
    "@profile_check_crates//tempfile",
]

rust_binary(
    name = "profile_check",
    srcs = ["src/main.rs"],
    crate_name = "profile_check",
    edition = "2024",
    visibility = ["//visibility:public"],
    deps = _DEPS,
)

rust_test(
    name = "profile_check_test",
    srcs = ["src/main.rs"],
    crate_name = "profile_check",
    edition = "2024",
    deps = _DEPS,
)
