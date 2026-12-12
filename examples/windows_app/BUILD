load("@rules_python//python:defs.bzl", "py_test")
load("@rules_rs//rs:rust_binary.bzl", "rust_binary")
load("//deploy/windows:msix.bzl", "msix_bundle")

package(default_visibility = ["//visibility:public"])

rust_binary(
    name = "hello",
    srcs = ["main.rs"],
    edition = "2024",
)

msix_bundle(
    name = "hello_msix",
    assets = [
        "assets/Square150x150Logo.png",
        "assets/Square44x44Logo.png",
        "assets/StoreLogo.png",
    ],
    description = "Hello world MSIX example",
    display_name = "Hello",
    executable = "hello.exe",
    identity_name = "com.example.hello",
    payload = {":hello": "hello.exe"},
    publisher = "CN=Example",
)

py_test(
    name = "hello_msix_test",
    srcs = ["msix_test.py"],
    args = ["$(rootpath :hello_msix)"],
    data = [":hello_msix"],
    main = "msix_test.py",
)
