load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("@rules_rs//rs:rust_test.bzl", "rust_test")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

_DEPS = [
    "@pkg_pack_crates//embala-pkg",
    "@pkg_pack_crates//plist",
    "@pkg_pack_crates//tempfile",
    "@pkg_pack_crates//zip",
]

rust_binary(
    name = "pkg_pack",
    srcs = ["src/main.rs"],
    crate_name = "pkg_pack",
    edition = "2024",
    visibility = ["//visibility:public"],
    deps = _DEPS,
)

rust_test(
    name = "pkg_pack_test",
    srcs = ["src/main.rs"],
    crate_name = "pkg_pack",
    edition = "2024",
    deps = _DEPS,
)
