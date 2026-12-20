load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("@rules_rs//rs:rust_test.bzl", "rust_test")

exports_files([
    "Cargo.lock",
    "Cargo.toml",
])

_DEPS = [
    "@secretctl_crates//aes-gcm",
    "@secretctl_crates//argon2",
    "@secretctl_crates//base64",
    "@secretctl_crates//hkdf",
    "@secretctl_crates//jsonwebtoken",
    "@secretctl_crates//keyring",
    "@secretctl_crates//keystore-core",
    "@secretctl_crates//keystore-pkcs12",
    "@secretctl_crates//ml-kem",
    "@secretctl_crates//plist",
    "@secretctl_crates//rand",
    "@secretctl_crates//rcgen",
    "@secretctl_crates//rsa",
    "@secretctl_crates//serde",
    "@secretctl_crates//serde_json",
    "@secretctl_crates//sha2",
    "@secretctl_crates//tempfile",
    "@secretctl_crates//ureq",
    "@secretctl_crates//x25519-dalek",
    "@secretctl_crates//zeroize",
]

rust_binary(
    name = "secretctl",
    srcs = [
        "src/appstore.rs",
        "src/client.rs",
        "src/credentials.rs",
        "src/crypto.rs",
        "src/main.rs",
        "src/profile.rs",
        "src/signing.rs",
        "src/tls.rs",
    ],
    crate_name = "secretctl",
    edition = "2024",
    visibility = ["//visibility:public"],
    deps = _DEPS,
)

rust_test(
    name = "secretctl_test",
    srcs = [
        "src/appstore.rs",
        "src/client.rs",
        "src/credentials.rs",
        "src/crypto.rs",
        "src/main.rs",
        "src/profile.rs",
        "src/signing.rs",
        "src/tls.rs",
    ],
    crate_name = "secretctl",
    crate_root = "src/main.rs",
    edition = "2024",
    deps = _DEPS,
)

filegroup(
    name = "secretctl_bin",
    srcs = [":secretctl"],
    visibility = ["//visibility:public"],
)
