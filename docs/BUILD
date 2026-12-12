load("@bazel_skylib//:bzl_library.bzl", "bzl_library")
load("@stardoc//stardoc:stardoc.bzl", "stardoc")

# --- Our libraries ----------------------------------------------------------

bzl_library(
    name = "providers",
    srcs = ["//rust_xcross_toolkit:providers.bzl"],
)

bzl_library(
    name = "toolchain",
    srcs = ["//toolchains:toolchain.bzl"],
)

bzl_library(
    name = "extract",
    srcs = ["//rust_xcross_toolkit/private:extract.bzl"],
    deps = [":providers"],
)

bzl_library(
    name = "generate",
    srcs = ["//rust_xcross_toolkit/private:generate.bzl"],
    deps = [":toolchain"],
)

bzl_library(
    name = "config",
    srcs = ["//rust_xcross_toolkit/private:config.bzl"],
    deps = ["@bazel_lib//lib:copy_file"],
)

bzl_library(
    name = "rules_rust_providers",
    srcs = ["@rules_rust//rust/private:providers.bzl"],
)

bzl_library(
    name = "crate_names",
    srcs = ["//rust_xcross_toolkit/private:crate_names.bzl"],
    deps = [":rules_rust_providers"],
)

bzl_library(
    name = "uniffi_library",
    srcs = ["//rust_xcross_toolkit:uniffi_library.bzl"],
    deps = [
        ":config",
        ":crate_names",
        ":extract",
        ":generate",
        ":providers",
        ":toolchain",
        "@bazel_lib//lib:copy_file",
        "@rules_rs//rs:rust_shared_library",
        "@rules_rs//rs:rust_static_library",
    ],
)

bzl_library(
    name = "swift",
    srcs = ["//rust_xcross_toolkit:swift.bzl"],
    deps = [
        ":extract",
        ":providers",
        "@bazel_lib//lib:copy_file",
        "@rules_cc//cc:defs",
        "@rules_swift//swift",
    ],
)

bzl_library(
    name = "python",
    srcs = ["//rust_xcross_toolkit:python.bzl"],
    deps = [
        ":providers",
        "@bazel_lib//lib:copy_file",
        "@rules_python//python:defs",
    ],
)

# --- Generated docs ---------------------------------------------------------

stardoc(
    name = "providers_doc",
    out = "providers.md",
    input = "//rust_xcross_toolkit:providers.bzl",
    deps = [":providers"],
)

stardoc(
    name = "uniffi_library_doc",
    out = "uniffi_library.md",
    input = "//rust_xcross_toolkit:uniffi_library.bzl",
    deps = [":uniffi_library"],
)

stardoc(
    name = "swift_doc",
    out = "swift.md",
    input = "//rust_xcross_toolkit:swift.bzl",
    deps = [":swift"],
)

stardoc(
    name = "python_doc",
    out = "python.md",
    input = "//rust_xcross_toolkit:python.bzl",
    deps = [":python"],
)

stardoc(
    name = "toolchain_doc",
    out = "toolchain.md",
    input = "//toolchains:toolchain.bzl",
    deps = [":toolchain"],
)
