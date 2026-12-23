load("@rules_python//python:defs.bzl", "py_test")
load("//rust_xcross_toolkit/uniffi:defs.bzl", "uniffi_swift_library")

package(default_visibility = ["//visibility:public"])

exports_files(["uniffi.toml"])

uniffi_swift_library(
    name = "app_swift",
    library = "//examples/uniffi_tree/app",
)

py_test(
    name = "config_test",
    srcs = ["check_test.py"],
    args = ["$(rootpaths //examples/uniffi_tree/app)"],
    data = ["//examples/uniffi_tree/app"],
    main = "check_test.py",
)
