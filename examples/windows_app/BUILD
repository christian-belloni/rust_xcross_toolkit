load("@rules_python//python:defs.bzl", "py_test")
load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("//deploy/windows:msix.bzl", "msix_bundle")

package(default_visibility = ["//visibility:public"])

_ASSETS = [
    "assets/Square150x150Logo.png",
    "assets/Square44x44Logo.png",
    "assets/StoreLogo.png",
]

rust_binary(
    name = "hello",
    srcs = ["main.rs"],
    edition = "2024",
)

msix_bundle(
    name = "hello_msix",
    assets = _ASSETS,
    capabilities = ["internetClient"],
    description = "Hello world MSIX example",
    display_name = "Hello",
    executable = "hello.exe",
    identity_name = "com.example.hello",
    payload = {":hello": "hello.exe"},
    publisher = "CN=Example",
    restricted_capabilities = ["unvirtualizedResources"],
)

msix_bundle(
    name = "hello_msix_minimal",
    assets = _ASSETS,
    entry_point = "Windows.PartialTrustApplication",
    executable = "hello.exe",
    identity_name = "com.example.hello.minimal",
    payload = {":hello": "hello.exe"},
    run_full_trust = False,
)

py_test(
    name = "hello_msix_test",
    srcs = ["msix_test.py"],
    args = [
        "$(rootpath :hello_msix)",
        "$(rootpath :hello_msix_minimal)",
    ],
    data = [
        ":hello_msix",
        ":hello_msix_minimal",
    ],
    main = "msix_test.py",
)
