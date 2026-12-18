load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("@rules_rs//rs:rust_test.bzl", "rust_test")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

_DEPS = [
    "@dmg_pack_crates//fstool",
    "@dmg_pack_crates//tempfile",
    "@dmg_pack_crates//udif",
    "@dmg_pack_crates//zip",
]

rust_binary(
    name = "dmg_pack",
    srcs = ["src/main.rs"],
    crate_name = "dmg_pack",
    edition = "2024",
    visibility = ["//visibility:public"],
    deps = _DEPS,
)

rust_test(
    name = "dmg_pack_test",
    srcs = ["src/main.rs"],
    crate_name = "dmg_pack",
    edition = "2024",
    deps = _DEPS,
)
