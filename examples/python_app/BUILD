load("@rules_python//python:defs.bzl", "py_test")
load("//rust_xcross_toolkit/uniffi:defs.bzl", "uniffi_library", "uniffi_python_library")

package(default_visibility = ["//visibility:public"])

uniffi_library(
    name = "hello_world_rust",
    srcs = ["src/lib.rs"],
    # The uniffi proc-macros read Cargo.toml to derive package metadata.
    compile_data = ["Cargo.toml"],
    crate_name = "hello_world_python",
    languages = ["python"],
    deps = ["@rust_xcross_toolkit_uniffi_bindgen_crates//uniffi"],
)

uniffi_python_library(
    name = "hello_world_python",
    library = ":hello_world_rust",
)

py_test(
    name = "hello_world_python_test",
    srcs = ["HelloWorldTest.py"],
    main = "HelloWorldTest.py",
    deps = [":hello_world_python"],
)
