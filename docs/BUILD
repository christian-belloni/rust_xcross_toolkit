load("@bazel_skylib//:bzl_library.bzl", "bzl_library")
load("@stardoc//stardoc:stardoc.bzl", "stardoc")

# --- Our libraries ----------------------------------------------------------

bzl_library(
    name = "providers",
    srcs = ["//rust_xcross_toolkit/uniffi:providers.bzl"],
)

bzl_library(
    name = "uniffi_toolchain",
    srcs = ["//toolchains:uniffi_toolchain.bzl"],
)

bzl_library(
    name = "extract",
    srcs = ["//rust_xcross_toolkit/uniffi/private:extract.bzl"],
    deps = [":providers"],
)

bzl_library(
    name = "generate",
    srcs = ["//rust_xcross_toolkit/uniffi/private:generate.bzl"],
    deps = [":uniffi_toolchain"],
)

bzl_library(
    name = "config",
    srcs = ["//rust_xcross_toolkit/uniffi/private:config.bzl"],
    deps = ["@bazel_lib//lib:copy_file"],
)

bzl_library(
    name = "rules_rust_providers",
    srcs = ["@rules_rust//rust/private:providers.bzl"],
)

bzl_library(
    name = "crate_names",
    srcs = ["//rust_xcross_toolkit/uniffi/private:crate_names.bzl"],
    deps = [":rules_rust_providers"],
)

bzl_library(
    name = "uniffi_private_rules",
    srcs = [
        "//rust_xcross_toolkit/uniffi/private:android.bzl",
        "//rust_xcross_toolkit/uniffi/private:kotlin.bzl",
        "//rust_xcross_toolkit/uniffi/private:python.bzl",
        "//rust_xcross_toolkit/uniffi/private:swift.bzl",
        "//rust_xcross_toolkit/uniffi/private:uniffi_library.bzl",
    ],
    deps = [
        ":config",
        ":crate_names",
        ":extract",
        ":generate",
        ":providers",
        ":uniffi_toolchain",
        "@bazel_lib//lib:copy_file",
        "@rules_cc//cc:defs",
        "@rules_python//python:defs",
        "@rules_rs//rs:rust_shared_library",
        "@rules_rs//rs:rust_static_library",
        "@rules_swift//swift",
    ],
)

bzl_library(
    name = "uniffi_library",
    srcs = ["//rust_xcross_toolkit/uniffi:uniffi_library.bzl"],
    deps = [
        ":config",
        ":crate_names",
        ":extract",
        ":generate",
        ":providers",
        ":uniffi_private_rules",
        ":uniffi_toolchain",
        "@bazel_lib//lib:copy_file",
        "@rules_rs//rs:rust_shared_library",
        "@rules_rs//rs:rust_static_library",
    ],
)

bzl_library(
    name = "swift",
    srcs = ["//rust_xcross_toolkit/uniffi:swift.bzl"],
    deps = [
        ":extract",
        ":providers",
        ":uniffi_private_rules",
        "@bazel_lib//lib:copy_file",
        "@rules_cc//cc:defs",
        "@rules_swift//swift",
    ],
)

bzl_library(
    name = "python",
    srcs = ["//rust_xcross_toolkit/uniffi:python.bzl"],
    deps = [
        ":providers",
        ":uniffi_private_rules",
        "@bazel_lib//lib:copy_file",
        "@rules_python//python:defs",
    ],
)

# --- Packaging, signing and store rules ---------------------------------------

bzl_library(
    name = "packaging_toolchain",
    srcs = ["//toolchains:packaging_toolchain.bzl"],
    deps = ["@rules_apple_codesign//:codesign_bzl"],
)

bzl_library(
    name = "store_toolchain",
    srcs = ["//toolchains:store_toolchain.bzl"],
)

bzl_library(
    name = "packaging_providers",
    srcs = ["//rust_xcross_toolkit/packaging:providers.bzl"],
)

bzl_library(
    name = "signing_providers",
    srcs = ["//rust_xcross_toolkit/signing:providers.bzl"],
)

bzl_library(
    name = "store_providers",
    srcs = ["//rust_xcross_toolkit/store:providers.bzl"],
)

bzl_library(
    name = "packaging_private_rules",
    srcs = [
        "//rust_xcross_toolkit/packaging/private:android.bzl",
        "//rust_xcross_toolkit/packaging/private:apple.bzl",
        "//rust_xcross_toolkit/packaging/private:windows.bzl",
    ],
    deps = [
        ":packaging_providers",
        ":packaging_toolchain",
        ":signing_providers",
        "@bazel_skylib//rules:common_settings",
        "@rules_android//providers:providers_bzl",
        "@rules_apple//apple:providers",
    ],
)

bzl_library(
    name = "packaging_apple",
    srcs = ["//rust_xcross_toolkit/packaging:apple.bzl"],
    deps = [
        ":packaging_private_rules",
        ":packaging_providers",
        ":packaging_toolchain",
        ":signing_providers",
        "@bazel_skylib//rules:common_settings",
        "@rules_apple//apple:providers",
    ],
)

bzl_library(
    name = "packaging_android",
    srcs = ["//rust_xcross_toolkit/packaging:android.bzl"],
    deps = [
        ":packaging_private_rules",
        ":packaging_providers",
        "@rules_android//providers:providers_bzl",
    ],
)

bzl_library(
    name = "packaging_windows",
    srcs = ["//rust_xcross_toolkit/packaging:windows.bzl"],
    deps = [
        ":packaging_private_rules",
        ":packaging_providers",
        ":packaging_toolchain",
    ],
)

bzl_library(
    name = "signing_config",
    srcs = ["//rust_xcross_toolkit/signing:config.bzl"],
    deps = [
        ":signing_private",
        ":signing_providers",
        "@bazel_skylib//rules:common_settings",
    ],
)

bzl_library(
    name = "signing_apple",
    srcs = ["//rust_xcross_toolkit/signing:apple.bzl"],
    deps = [
        ":packaging_providers",
        ":packaging_toolchain",
        ":signing_private",
        ":signing_providers",
        ":store_providers",
        "@bazel_skylib//rules:common_settings",
    ],
)

bzl_library(
    name = "signing_android",
    srcs = ["//rust_xcross_toolkit/signing:android.bzl"],
    deps = [
        ":packaging_providers",
        ":packaging_toolchain",
        ":signing_private",
        ":signing_providers",
    ],
)

bzl_library(
    name = "signing_private",
    srcs = [
        "//rust_xcross_toolkit/signing/private:android.bzl",
        "//rust_xcross_toolkit/signing/private:apple.bzl",
        "//rust_xcross_toolkit/signing/private:config.bzl",
        "//rust_xcross_toolkit/signing/private:windows.bzl",
    ],
    deps = [
        ":packaging_providers",
        ":packaging_toolchain",
        ":signing_providers",
        ":store_providers",
        "@bazel_skylib//rules:common_settings",
    ],
)

bzl_library(
    name = "signing_windows",
    srcs = ["//rust_xcross_toolkit/signing:windows.bzl"],
    deps = [
        ":packaging_providers",
        ":packaging_toolchain",
        ":signing_private",
        ":signing_providers",
    ],
)

bzl_library(
    name = "store_private_rules",
    srcs = [
        "//rust_xcross_toolkit/store/private:credentials.bzl",
        "//rust_xcross_toolkit/store/private:upload.bzl",
    ],
    deps = [
        ":packaging_providers",
        ":store_providers",
        ":store_toolchain",
    ],
)

bzl_library(
    name = "store_credentials",
    srcs = ["//rust_xcross_toolkit/store:credentials.bzl"],
    deps = [
        ":store_private_rules",
        ":store_providers",
    ],
)

bzl_library(
    name = "store_upload",
    srcs = ["//rust_xcross_toolkit/store:upload.bzl"],
    deps = [
        ":packaging_providers",
        ":store_private_rules",
        ":store_providers",
        ":store_toolchain",
    ],
)

# --- Generated docs ---------------------------------------------------------

stardoc(
    name = "providers_doc",
    out = "providers.md",
    input = "//rust_xcross_toolkit/uniffi:providers.bzl",
    deps = [":providers"],
)

stardoc(
    name = "uniffi_library_doc",
    out = "uniffi_library.md",
    input = "//rust_xcross_toolkit/uniffi:uniffi_library.bzl",
    deps = [":uniffi_library"],
)

stardoc(
    name = "swift_doc",
    out = "swift.md",
    input = "//rust_xcross_toolkit/uniffi:swift.bzl",
    deps = [":swift"],
)

stardoc(
    name = "python_doc",
    out = "python.md",
    input = "//rust_xcross_toolkit/uniffi:python.bzl",
    deps = [":python"],
)

stardoc(
    name = "uniffi_toolchain_doc",
    out = "uniffi_toolchain.md",
    input = "//toolchains:uniffi_toolchain.bzl",
    deps = [":uniffi_toolchain"],
)

stardoc(
    name = "packaging_toolchain_doc",
    out = "packaging_toolchain.md",
    input = "//toolchains:packaging_toolchain.bzl",
    deps = [":packaging_toolchain"],
)

stardoc(
    name = "store_toolchain_doc",
    out = "store_toolchain.md",
    input = "//toolchains:store_toolchain.bzl",
    deps = [":store_toolchain"],
)

stardoc(
    name = "packaging_providers_doc",
    out = "packaging_providers.md",
    input = "//rust_xcross_toolkit/packaging:providers.bzl",
    deps = [":packaging_providers"],
)

stardoc(
    name = "signing_providers_doc",
    out = "signing_providers.md",
    input = "//rust_xcross_toolkit/signing:providers.bzl",
    deps = [":signing_providers"],
)

stardoc(
    name = "signing_config_doc",
    out = "signing_config.md",
    input = "//rust_xcross_toolkit/signing:config.bzl",
    deps = [":signing_config"],
)

stardoc(
    name = "store_providers_doc",
    out = "store_providers.md",
    input = "//rust_xcross_toolkit/store:providers.bzl",
    deps = [":store_providers"],
)

stardoc(
    name = "packaging_apple_doc",
    out = "packaging_apple.md",
    input = "//rust_xcross_toolkit/packaging:apple.bzl",
    deps = [":packaging_apple"],
)

stardoc(
    name = "packaging_android_doc",
    out = "packaging_android.md",
    input = "//rust_xcross_toolkit/packaging:android.bzl",
    deps = [":packaging_android"],
)

stardoc(
    name = "packaging_windows_doc",
    out = "packaging_windows.md",
    input = "//rust_xcross_toolkit/packaging:windows.bzl",
    deps = [":packaging_windows"],
)

stardoc(
    name = "signing_apple_doc",
    out = "signing_apple.md",
    input = "//rust_xcross_toolkit/signing:apple.bzl",
    deps = [":signing_apple"],
)

stardoc(
    name = "signing_android_doc",
    out = "signing_android.md",
    input = "//rust_xcross_toolkit/signing:android.bzl",
    deps = [":signing_android"],
)

stardoc(
    name = "signing_windows_doc",
    out = "signing_windows.md",
    input = "//rust_xcross_toolkit/signing:windows.bzl",
    deps = [":signing_windows"],
)

bzl_library(
    name = "secret_store_providers",
    srcs = ["//rust_xcross_toolkit/secret_store:providers.bzl"],
)

bzl_library(
    name = "secret_store_private_find",
    srcs = ["//rust_xcross_toolkit/secret_store/private:find.bzl"],
)

bzl_library(
    name = "secret_store_private_rules",
    srcs = [
        "//rust_xcross_toolkit/secret_store/private:android.bzl",
        "//rust_xcross_toolkit/secret_store/private:apple.bzl",
    ],
    deps = [
        ":secret_store_private_find",
        ":secret_store_providers",
        ":signing_providers",
        ":store_providers",
    ],
)

bzl_library(
    name = "secret_store_apple",
    srcs = ["//rust_xcross_toolkit/secret_store:apple.bzl"],
    deps = [
        ":secret_store_private_find",
        ":secret_store_private_rules",
        ":secret_store_providers",
        ":signing_providers",
        ":store_providers",
        "@rules_apple_codesign//:providers_bzl",
    ],
)

bzl_library(
    name = "secret_store_android",
    srcs = ["//rust_xcross_toolkit/secret_store:android.bzl"],
    deps = [
        ":secret_store_private_find",
        ":secret_store_private_rules",
        ":secret_store_providers",
        ":signing_providers",
        ":store_providers",
    ],
)

stardoc(
    name = "secret_store_android_doc",
    out = "secret_store_android.md",
    input = "//rust_xcross_toolkit/secret_store:android.bzl",
    deps = [":secret_store_android"],
)

stardoc(
    name = "secret_store_apple_doc",
    out = "secret_store_apple.md",
    input = "//rust_xcross_toolkit/secret_store:apple.bzl",
    deps = [":secret_store_apple"],
)

stardoc(
    name = "store_credentials_doc",
    out = "store_credentials.md",
    input = "//rust_xcross_toolkit/store:credentials.bzl",
    deps = [":store_credentials"],
)

stardoc(
    name = "store_upload_doc",
    out = "store_upload.md",
    input = "//rust_xcross_toolkit/store:upload.bzl",
    deps = [":store_upload"],
)
