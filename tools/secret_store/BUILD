load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("@rules_rs//rs:rust_test.bzl", "rust_test")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

_SRCS = [
    "src/api.rs",
    "src/auth.rs",
    "src/config.rs",
    "src/db.rs",
    "src/main.rs",
    "src/postgres_backend.rs",
    "src/s3.rs",
    "src/storage.rs",
    "src/web.rs",
]

_DEPS = [
    "@secret_store_crates//argon2",
    "@secret_store_crates//axum",
    "@secret_store_crates//base64",
    "@secret_store_crates//chrono",
    "@secret_store_crates//hmac",
    "@secret_store_crates//minijinja",
    "@secret_store_crates//postgres",
    "@secret_store_crates//rand",
    "@secret_store_crates//redb",
    "@secret_store_crates//serde",
    "@secret_store_crates//serde_json",
    "@secret_store_crates//sha2",
    "@secret_store_crates//tempfile",
    "@secret_store_crates//tokio",
    "@secret_store_crates//ureq",
]

rust_binary(
    name = "secret_store",
    srcs = _SRCS,
    compile_data = [
        "static/app.css",
        "static/pico.min.css",
    ],
    crate_name = "secret_store",
    crate_root = "src/main.rs",
    edition = "2024",
    visibility = ["//visibility:public"],
    deps = _DEPS,
)

rust_test(
    name = "secret_store_test",
    srcs = _SRCS,
    compile_data = [
        "static/app.css",
        "static/pico.min.css",
    ],
    crate_name = "secret_store",
    crate_root = "src/main.rs",
    edition = "2024",
    deps = _DEPS,
)
